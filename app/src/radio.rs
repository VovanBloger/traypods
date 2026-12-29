//! Power the default *Bluetooth* radio on demand through the Windows Runtime.
//! ABI checked against Windows.Devices.winmd and Windows.Foundation.winmd.
//! Run on the dedicated radio worker. Never request access for inspection.
use crate::{
    com::{invoke, Object, Raw},
    os::{wide, Stop},
};
use core::ptr::null_mut;
use windows_sys::core::GUID;
const BT: i32 = 3;
const ON: i32 = 1;
const OFF: i32 = 2;
const ALLOWED: i32 = 1;
const ADAPTER_STATICS: u128 = 0x8b02fb6a_ac4c_4741_8661_8eab7d17ea9f;
const RADIO_STATICS: u128 = 0x5fb6a12e_67cb_46ae_aae9_65919f86eff4;
const ASYNC_INFO: u128 = 0x00000036_0000_0000_c000_000000000046;

// Use the WinRT API sets. Linking a second combase.dll import library
// beside windows-sys can leave the GNU import address table incomplete.
#[link(
    name = "api-ms-win-core-winrt-l1-1-0.dll",
    kind = "raw-dylib",
    modifiers = "+verbatim"
)]
extern "system" {
    fn RoInitialize(kind: u32) -> i32;
    fn RoUninitialize();
    fn RoGetActivationFactory(name: Raw, iid: *const GUID, out: *mut Raw) -> i32;
}
#[link(
    name = "api-ms-win-core-winrt-string-l1-1-0.dll",
    kind = "raw-dylib",
    modifiers = "+verbatim"
)]
extern "system" {
    fn WindowsCreateString(src: *const u16, len: u32, result: *mut Raw) -> i32;
    fn WindowsDeleteString(s: Raw) -> i32;
}
struct Runtime;
impl Runtime {
    fn enter() -> Option<Self> {
        // RO_INIT_MULTITHREADED. The UI and its COM objects stay in their STA.
        (unsafe { RoInitialize(1) } >= 0).then(|| Self)
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
fn factory(class: &str, iid: u128) -> Option<Object> {
    let s = wide(class);
    let mut h = null_mut();
    let mut p = null_mut();
    unsafe {
        if WindowsCreateString(s.as_ptr(), (s.len() - 1) as u32, &mut h) < 0 {
            return None;
        }
        let result = RoGetActivationFactory(h, &GUID::from_u128(iid), &mut p);
        WindowsDeleteString(h);
        Object::owned(result, p)
    }
}
// These calls share IAsyncOperation<T>. Inspect via IAsyncInfo, then call
// GetResults with the specific return type. Stop polling on failure or exit.
fn completed(op: &Object, stop: &Stop) -> Option<()> {
    let mut raw = null_mut();
    let hr = unsafe { invoke!(op,0,*const GUID=>&GUID::from_u128(ASYNC_INFO),*mut Raw=>&mut raw) };
    let info = Object::owned(hr, raw)?;
    let deadline = stop.shorter(5000);
    loop {
        if deadline.stopped() {
            unsafe {
                invoke!(info, 9,);
            }
            return None;
        }
        let mut status = 0i32;
        if unsafe { invoke!(info,7,*mut i32=>&mut status) } < 0 {
            return None;
        }
        match status {
            1 => return Some(()),
            0 => {
                deadline.sleep(12);
            }
            _ => return None,
        }
    }
}
// Only for WinRT getters returning IAsyncOperation<runtime class>.
unsafe fn class_result(obj: &Object, index: usize, stop: &Stop) -> Option<Object> {
    if stop.stopped() {
        return None;
    }
    let mut raw = null_mut();
    let hr = invoke!(obj,index,*mut Raw=>&mut raw);
    let op = Object::owned(hr, raw)?;
    completed(&op, stop)?;
    let mut result = null_mut();
    let hr = invoke!(op,8,*mut Raw=>&mut result);
    Object::owned(hr, result)
}
fn access_allowed(op: Object, stop: &Stop) -> bool {
    if completed(&op, stop).is_none() {
        return false;
    }
    let mut result = 0;
    unsafe { invoke!(op,8,*mut i32=>&mut result) >= 0 && result == ALLOWED }
}
trait Radio {
    fn kind(&self) -> Option<i32>;
    fn state(&self) -> Option<i32>;
    fn request(&self, stop: &Stop) -> bool;
    fn turn_on(&self, stop: &Stop) -> bool;
}
struct Bluetooth(Object);
impl Radio for Bluetooth {
    fn kind(&self) -> Option<i32> {
        let mut n = 0;
        (unsafe { invoke!(self.0,11,*mut i32=>&mut n) } >= 0).then_some(n)
    }
    fn state(&self) -> Option<i32> {
        let mut n = 0;
        (unsafe { invoke!(self.0,9,*mut i32=>&mut n) } >= 0).then_some(n)
    }
    fn request(&self, stop: &Stop) -> bool {
        let Some(stat) = factory("Windows.Devices.Radios.Radio", RADIO_STATICS) else {
            return false;
        };
        if stop.stopped() {
            return false;
        }
        let mut raw = null_mut();
        let hr = unsafe { invoke!(stat,9,*mut Raw=>&mut raw) };
        Object::owned(hr, raw).is_some_and(|op| access_allowed(op, stop))
    }
    fn turn_on(&self, stop: &Stop) -> bool {
        let mut raw = null_mut();
        let hr = unsafe { invoke!(self.0,6,i32=>ON,*mut Raw=>&mut raw) };
        Object::owned(hr, raw).is_some_and(|op| access_allowed(op, stop))
    }
}
fn default_radio(stop: &Stop) -> Option<(u64, Bluetooth)> {
    let adapter = factory(
        "Windows.Devices.Bluetooth.BluetoothAdapter",
        ADAPTER_STATICS,
    )?;
    let adapter = unsafe { class_result(&adapter, 8, stop) }?;
    let mut address = 0u64;
    if unsafe { invoke!(adapter,7,*mut u64=>&mut address) } < 0
        || address == 0
        || address >= 0xffffffffffff
    {
        return None;
    }
    let radio = unsafe { class_result(&adapter, 13, stop) }?;
    Some((address, Bluetooth(radio)))
}
fn ensure(r: &impl Radio, stop: &Stop) -> bool {
    if stop.stopped() || r.kind() != Some(BT) {
        return false;
    }
    match r.state() {
        Some(ON) => return true,
        Some(OFF) => {}
        _ => return false,
    }
    if !r.request(stop) || stop.stopped() || r.kind() != Some(BT) {
        return false;
    }
    // State may have changed while Windows was asking for consent.
    match r.state() {
        Some(ON) => return true,
        Some(OFF) => {}
        _ => return false,
    }
    if stop.stopped() || !r.turn_on(stop) {
        return false;
    }
    for _ in 0..30 {
        if r.state() == Some(ON) {
            return true;
        }
        if !stop.sleep(100) {
            return false;
        }
    }
    !stop.stopped() && r.state() == Some(ON)
}
pub fn enable_bluetooth(stop: &Stop) -> Option<u64> {
    let _rt = Runtime::enter()?;
    let (address, radio) = default_radio(stop)?;
    ensure(&radio, stop).then_some(address)
}

// Read-only, independently callable from a running legacy installation.
// This path cannot call ensure(), RequestAccessAsync() or SetStateAsync().
pub fn inspect() -> Option<(bool, bool, bool)> {
    let job = crate::os::Task::spawn(|| -> Option<(bool, bool, bool)> {
        let _rt = Runtime::enter()?;
        let (id, dev) = default_radio(&Stop::new(6000)?)?;
        let status = dev.state()?;
        drop(factory("Windows.Devices.Radios.Radio", RADIO_STATICS)?);
        Some((
            dev.kind()? == BT,
            status == ON,
            crate::blue::address() == Some(id),
        ))
    })?;
    job.join(7000).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;
    struct Stub {
        kind: i32,
        state: Cell<i32>,
        allow: bool,
        cancel: bool,
        requested: Cell<bool>,
        switched: Cell<bool>,
    }
    impl Radio for Stub {
        fn kind(&self) -> Option<i32> {
            Some(self.kind)
        }
        fn state(&self) -> Option<i32> {
            Some(self.state.get())
        }
        fn request(&self, stop: &Stop) -> bool {
            self.requested.set(true);
            if self.cancel {
                stop.cancel()
            }
            self.allow
        }
        fn turn_on(&self, _: &Stop) -> bool {
            self.switched.set(true);
            self.state.set(ON);
            true
        }
    }
    #[test]
    fn bluetooth_only_after_access() {
        for kind in [0, 1, 2, BT, 4] {
            for state in [0, ON, OFF, 3] {
                for allow in [false, true] {
                    for cancel in [false, true] {
                        let radio = Stub {
                            kind,
                            state: Cell::new(state),
                            allow,
                            cancel,
                            requested: Cell::new(false),
                            switched: Cell::new(false),
                        };
                        let asked = kind == BT && state == OFF;
                        let changed = asked && allow && !cancel;
                        assert_eq!(
                            ensure(&radio, &Stop::new(1000).unwrap()),
                            kind == BT && state == ON || changed
                        );
                        assert_eq!(radio.requested.get(), asked);
                        assert_eq!(radio.switched.get(), changed);
                    }
                }
            }
        }
    }
    #[test]
    #[ignore]
    fn read_only_windows_runtime() {
        let result = inspect().expect("WinRT radio");
        println!(
            "WinRT: bluetooth={}, enabled={}, matches classic={}",
            result.0, result.1, result.2
        );
        assert!(result.0);
        if result.1 {
            assert!(result.2)
        }
    }
}
