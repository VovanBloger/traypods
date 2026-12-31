//! Optional client of the WPods 0.4.5 message-pipe ABI. No service management,
//! radio ownership, pairing, microphone traffic, keys or device preferences.
//! Reference: FPNDev/wpods, src/WPods.Service/Protocol.cs (wire layout only).
use super::super::windows::DeviceIo;
use super::stream::{self, read, write, Framing, LIMIT};
use super::{Failure, Mode, Result, Shared};
use crate::os::Handle;
use core::ptr::{null, null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Storage::FileSystem::*,
        System::{Pipes::*, Services::*},
    },
};

const PATH: *const u16 = w!(r"\\.\pipe\WPods.Aap");
pub(super) fn advertised() -> bool {
    !cfg!(test) && unsafe { WaitNamedPipeW(PATH, NMPWAIT_NOWAIT) != 0 }
}

struct Service(SC_HANDLE);
impl Drop for Service {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
impl Service {
    fn open(name: *const u16) -> Result<Self> {
        unsafe {
            let manager = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
            if manager.is_null() {
                return Err(Failure::Gone);
            }
            let manager = Self(manager);
            let handle = OpenServiceW(manager.0, name, SERVICE_QUERY_STATUS);
            if handle.is_null() {
                return Err(Failure::Gone);
            }
            Ok(Self(handle))
        }
    }
    fn owner(&self) -> Option<u32> {
        let mut state = SERVICE_STATUS_PROCESS::default();
        let ok = unsafe {
            QueryServiceStatusEx(
                self.0,
                SC_STATUS_PROCESS_INFO,
                (&raw mut state).cast(),
                size_of_val(&state) as u32,
                &mut 0,
            )
        };
        (ok != 0
            && state.dwCurrentState == SERVICE_RUNNING
            && state.dwServiceType == SERVICE_WIN32_OWN_PROCESS
            && state.dwProcessId != 0)
            .then_some(state.dwProcessId)
    }
}

// The name is only a hint. Ask SCM before and after CreateFile and send no
// bytes (even the address) until the kernel-reported pipe owner matches.
fn connect(path: *const u16, owner: impl Fn() -> Option<u32>) -> Result<DeviceIo> {
    let pid = owner().filter(|&n| n != 0).ok_or(Failure::Gone)?;
    let handle = unsafe {
        CreateFileW(
            path,
            FILE_READ_DATA
                | FILE_WRITE_DATA
                | FILE_READ_ATTRIBUTES
                | FILE_WRITE_ATTRIBUTES
                | SYNCHRONIZE,
            0,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS,
            null_mut(),
        )
    };
    let handle = Handle::from(handle).ok_or(Failure::Busy)?;
    let mut server = 0;
    if unsafe { GetNamedPipeServerProcessId(handle.0, &mut server) } == 0
        || server != pid
        || owner() != Some(pid)
        || unsafe { SetNamedPipeHandleState(handle.0, &PIPE_READMODE_MESSAGE, null(), null()) } == 0
    {
        return Err(Failure::Invalid);
    }
    Ok(DeviceIo(handle))
}

// WaitNamedPipe is only a timing hint. It can return false for a valid
// service whose next listener is not waiting yet. Pin its current identity
// and recheck it before and after opening the first actual channel.
#[cfg(feature = "airpods-bridge")]
pub(super) fn bridge_owner() -> Option<u32> {
    if cfg!(test) {
        return None;
    }
    Service::open(w!("TrayPodsAap")).ok()?.owner()
}

#[cfg(feature = "airpods-bridge")]
pub(super) fn bridge_channel(expected: u32) -> Result<DeviceIo> {
    if cfg!(test) {
        return Err(Failure::Gone);
    }
    let service = Service::open(w!("TrayPodsAap"))?;
    connect(w!(r"\\.\pipe\TrayPods.Aap.2"), || {
        service.owner().filter(|&pid| pid == expected)
    })
}

pub(super) fn run(addr: u64, shared: &Shared, same: &impl Fn() -> bool) -> Result<Mode> {
    if cfg!(test) || shared.stop.stopped() {
        return Err(Failure::Gone);
    }
    let service = Service::open(w!("WPodsService"))?;
    let io = connect(PATH, || service.owner())?;
    exchange(&io, addr, shared, same)
}

fn opened(reply: &[u8]) -> Result<()> {
    match reply {
        [2, 0, 0, 0, 0] => Ok(()),
        [2, 170, 0, 0, 0] => Err(Failure::Busy),
        [2, _, _, _, _] => Err(Failure::Gone),
        _ => Err(Failure::Invalid),
    }
}
fn exchange(io: &DeviceIo, addr: u64, shared: &Shared, same: &impl Fn() -> bool) -> Result<Mode> {
    if !(1..0xffff_ffff_ffff).contains(&addr) || !same() {
        return Err(Failure::Gone);
    }
    let mut hello = [0; 10];
    hello[..2].copy_from_slice(b"AP");
    hello[2..].copy_from_slice(&addr.to_le_bytes());
    let initial = shared.stop.shorter(15_000);
    let mut buf = [0; LIMIT];
    write(io, &initial, &hello)?;
    opened(read(io, &initial, &mut buf)?)?;
    stream::exchange(io, Framing::Service, shared, same)
}

#[cfg(test)]
pub(super) mod tests;
