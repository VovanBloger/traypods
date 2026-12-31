//! Only the control endpoint registered for this specific paired stereo device.
//! Opening a Windows audio output or an arbitrary BLE peripheral is not an AAP session.
use super::{Slot, Subscribe};
use crate::{
    devices,
    os::{self, Handle, Stop},
};
use alloc::vec::Vec;
use core::ptr::{null, null_mut};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::DeviceAndDriverInstallation::*, Foundation::*, Storage::FileSystem::*,
        System::IO::*,
    },
};

const MAGIC: GUID = GUID::from_u128(0x9eec98bb_3c54_45d4_a843_7900c4635e08);
const MAGIC_SUFFIX: &str = "#{9EEC98BB-3C54-45D4-A843-7900C4635E08}";
#[cfg(feature = "airpods-controls")]
const PROFILE: GUID = GUID::from_u128(0x10f099bf_0838_413a_9abe_0a772795bfd0);
#[cfg(feature = "airpods-controls")]
const PROFILE_SUFFIX: &str = "#{10F099BF-0838-413A-9ABE-0A772795BFD0}";
const MAC_SUFFIX: &str = "_C";
const APPLE: &str = "_VID&0001004C_PID&";

fn address(instance: &str) -> Option<u64> {
    let tail = instance.rsplit_once('&')?.1;
    let (digits, tag) = tail.split_once(MAC_SUFFIX)?;
    if digits.len() != 12
        || !digits.bytes().all(|b| b.is_ascii_hexdigit())
        || tag.len() != 8
        || !tag.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let addr = u64::from_str_radix(digits, 16).ok()?;
    (addr != 0 && addr != 0xffff_ffff_ffff).then_some(addr)
}

pub(super) fn stereo_address(node: &str, pid: u16) -> Option<u64> {
    if devices::apple_pid(node) != Some(pid) {
        return None;
    }
    let path = node.to_ascii_uppercase();
    let (service, instance) = path.strip_prefix(r"BTHENUM\")?.split_once('\\')?;
    if !service.starts_with("{0000110B-0000-1000-8000-00805F9B34FB}") || instance.contains('\\') {
        return None;
    }
    address(instance)
}

#[cfg(test)]
pub(super) fn is_interface(path: &str, pid: u16, addr: u64) -> bool {
    matches_interface(path, pid, addr, MAGIC_SUFFIX)
}

fn matches_interface(path: &str, pid: u16, addr: u64, suffix: &str) -> bool {
    let path = path.to_ascii_uppercase();
    let Some(rest) = path.strip_prefix(r"\\?\BTHENUM#") else {
        return false;
    };
    let Some(rest) = rest.strip_suffix(suffix) else {
        return false;
    };
    if rest.contains(['\\', '/', '\0']) {
        return false;
    }
    let Some((svc, instance)) = rest.split_once('#') else {
        return false;
    };
    let Some(vid) = svc.strip_prefix("{74EC2172-0BAD-4D01-8F77-997B2BE0722A}") else {
        return false;
    };
    let Some(product) = vid.strip_prefix(APPLE) else {
        return false;
    };
    product.len() == 4
        && product.bytes().all(|b| b.is_ascii_hexdigit())
        && u16::from_str_radix(product, 16) == Ok(pid)
        && !instance.contains('#')
        && address(instance) == Some(addr)
}

pub(super) fn present() -> bool {
    registered(&MAGIC)
}
#[cfg(feature = "airpods-controls")]
pub(super) fn has_driver() -> bool {
    registered(&PROFILE)
}
fn registered(class: &GUID) -> bool {
    // The hidden tray fixtures must never open a real device.
    if cfg!(test) {
        return false;
    }
    let mut size = 0;
    unsafe {
        CM_Get_Device_Interface_List_SizeW(
            &mut size,
            class,
            null(),
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        ) == CR_SUCCESS
            && (2..=65536).contains(&size)
    }
}

pub(super) fn select_path(all: &[u16], pid: u16, addr: u64, suffix: &str) -> Option<Vec<u16>> {
    // CM returns a MULTI_SZ list. An ambiguous match must not choose the
    // first of two devices, even when both have the same product name.
    if !all.ends_with(&[0, 0]) {
        return None;
    }
    let end = all.windows(2).position(|pair| pair == [0, 0])?;
    if all[end..].iter().any(|&v| v != 0) {
        return None;
    }
    let mut hit = None;
    for name in all[..end].split(|&c| c == 0) {
        if name.is_empty() {
            return None;
        }
        if matches_interface(&os::text(name), pid, addr, suffix) && hit.replace(name).is_some() {
            return None;
        }
    }
    let mut z = hit?.to_vec();
    z.push(0);
    Some(z)
}
fn interface(pid: u16, addr: u64, class: &GUID, suffix: &str) -> Option<Vec<u16>> {
    for _ in 0..3 {
        let mut size = 0u32;
        let flags = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
        if unsafe { CM_Get_Device_Interface_List_SizeW(&mut size, class, null(), flags) }
            != CR_SUCCESS
        {
            return None;
        }
        if size < 2 {
            return None;
        }
        if size > 65536 {
            return None;
        }
        let mut all = vec![0u16; size as usize];
        match unsafe { CM_Get_Device_Interface_ListW(class, null(), all.as_mut_ptr(), size, flags) }
        {
            CR_BUFFER_SMALL => continue,
            CR_SUCCESS => {}
            _ => return None,
        }
        return select_path(&all, pid, addr, suffix);
    }
    None
}

pub(super) struct DeviceIo(pub(super) Handle);
impl DeviceIo {
    pub(super) fn open(path: &[u16]) -> Option<Self> {
        if path.last() != Some(&0) {
            return None;
        }
        // Do not compete with another reader (for example MagicPods).
        let h = unsafe {
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            )
        };
        Handle::from(h).map(Self)
    }

    // Keep the buffers, event and OVERLAPPED alive through cancellation. We never
    // queue another request behind a pending read on a sequential profile driver.
    pub(super) fn transfer(
        &self,
        stop: &Stop,
        start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32,
    ) -> Option<usize> {
        let event = Handle::event()?;
        let mut ov = OVERLAPPED {
            hEvent: event.0,
            ..Default::default()
        };
        let mut count = 0u32;
        if stop.stopped() {
            return None;
        }
        let h = self.0 .0;
        if start(h, &mut ov) == 0 {
            let e = unsafe { GetLastError() };
            if e != ERROR_IO_PENDING {
                return None;
            }
            stop.sleep_or_event(&event, u32::MAX);
            if !event.wait(0) {
                unsafe {
                    CancelIoEx(h, &ov);
                    GetOverlappedResult(h, &ov, &mut count, 1);
                }
                return None;
            }
        }
        if unsafe { GetOverlappedResult(h, &ov, &mut count, 1) } == 0 {
            return None;
        }
        if count == 0 {
            return None;
        }
        (!stop.stopped()).then_some(count as usize)
    }
    fn subscribe(&self, request: Subscribe, stop: &Stop) -> Option<()> {
        let data = request.bytes();
        let n = self.transfer(&stop.shorter(850), |h, ov| unsafe {
            WriteFile(h, data.as_ptr(), data.len() as u32, null_mut(), ov)
        })?;
        (n == data.len()).then_some(())
    }
    fn receive(&self, stop: &Stop, slot: &Slot) -> Option<()> {
        let mut buf = [0u8; 4096];
        self.subscribe(Subscribe::Hello, stop)?;
        self.subscribe(Subscribe::Notifications, stop)?;
        // Cap both noisy and silent endpoints. Never persist raw notifications.
        for _ in 0..256 {
            let n = self.transfer(stop, |h, ov| unsafe {
                ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, null_mut(), ov)
            })?;
            slot.report(buf.get(..n)?);
        }
        Some(())
    }
}

#[cfg(feature = "airpods-controls")]
pub(super) fn control_path(pid: u16, addr: u64, raw: bool) -> Option<Vec<u16>> {
    if cfg!(test) {
        return None;
    }
    if raw {
        interface(pid, addr, &MAGIC, MAGIC_SUFFIX)
    } else {
        interface(pid, addr, &PROFILE, PROFILE_SUFFIX)
    }
}

pub(super) fn observe(id: &str, pid: u16, stop: &Stop, slot: &Slot) -> Option<()> {
    let addr = stereo_address(&devices::node_id(id), pid)?;
    let path = interface(pid, addr, &MAGIC, MAGIC_SUFFIX)?;
    if stop.stopped() {
        return None;
    }
    DeviceIo::open(&path)?.receive(stop, slot)
}

#[cfg(test)]
#[path = "pipe_tests.rs"]
mod pipe_tests;
