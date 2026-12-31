//! A real local message-pipe client with the desktop's access mask and
//! process pin. Only the administrative allow-list authorizes a pair.
use crate::{
    os::{self, ok, Handle},
    Result,
};
use alloc::vec::Vec;
use core::ptr::{null, null_mut};
use traypods_aap::{
    lab::ADDR,
    order::{Client, Pair, MAX_MESSAGE},
    protocol::Mode,
};
use windows_sys::Win32::{
    Storage::FileSystem::*,
    System::{Pipes::*, Threading::Sleep},
};

pub(super) struct Pipe(Handle);
impl Pipe {
    pub(super) fn connect(name: &str) -> Result<Self> {
        let until = os::tick() + 1800;
        let n = os::wide(name);
        loop {
            let file = unsafe {
                CreateFileW(
                    n.as_ptr(),
                    FILE_READ_DATA
                        | FILE_WRITE_DATA
                        | FILE_READ_ATTRIBUTES
                        | FILE_WRITE_ATTRIBUTES
                        | SYNCHRONIZE,
                    0,
                    null(),
                    OPEN_EXISTING,
                    SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS,
                    null_mut(),
                )
            };
            if let Ok(h) = Handle::take(file) {
                let mut pid = 0;
                ok(
                    unsafe { GetNamedPipeServerProcessId(h.0, &mut pid) },
                    "owner PID",
                )?;
                if pid != os::pid() {
                    return Err("service owner not pinned");
                }
                ok(
                    unsafe { SetNamedPipeHandleState(h.0, &PIPE_READMODE_MESSAGE, null(), null()) },
                    "message mode",
                )?;
                return Ok(Self(h));
            }
            if os::tick() >= until {
                return Err("missing menu pipe");
            }
            unsafe { Sleep(10) };
        }
    }
    pub(super) fn read(&self) -> Result<Vec<u8>> {
        let until = os::tick() + 1300;
        loop {
            let mut n = 0;
            ok(
                unsafe { PeekNamedPipe(self.0 .0, null_mut(), 0, null_mut(), null_mut(), &mut n) },
                "menu disconnected",
            )?;
            if n != 0 {
                if n as usize > MAX_MESSAGE {
                    return Err("invalid reply size");
                }
                let mut msg = vec![0; n as usize];
                if os::read(self.0 .0, &mut msg)? != msg.len() {
                    return Err("incomplete message");
                }
                return Ok(msg);
            }
            if os::tick() >= until {
                return Err("menu response timeout");
            }
            unsafe { Sleep(4) };
        }
    }
    fn call(&self, c: &mut Client, mode: Option<Mode>) -> Result<Option<Mode>> {
        let msg = c.request(mode).map_err(|_| "client request")?;
        os::write(self.0 .0, &msg)?;
        c.reply(&self.read()?).map_err(|_| "untrusted reply")
    }
}
fn client(addr: u64) -> Client {
    Client::new(Pair::new(addr, 0x200a).unwrap())
}
pub fn switch(name: &str, expected: Mode, mode: Mode) -> Result<()> {
    let p = Pipe::connect(name)?;
    let mut c = client(ADDR);
    let until = os::tick() + 1500;
    loop {
        if let Some(current) = p.call(&mut c, None)? {
            if current != expected {
                return Err("wrong previous mode");
            }
            break;
        }
        if os::tick() >= until {
            return Err("no initial mode");
        }
        unsafe { Sleep(10) };
    }
    if p.call(&mut c, Some(mode))?.is_some() || c.confirmed().is_some() {
        return Err("premature success");
    }
    for _ in 0..25 {
        if p.call(&mut c, None)? == Some(mode) && c.confirmed() == Some(mode) {
            return Ok(());
        }
        unsafe { Sleep(20) };
    }
    Err("no fresh headset report")
}
pub fn reject(name: &str, call: bool) -> Result<()> {
    let p = Pipe::connect(name)?;
    let mut c = client(if call { ADDR } else { ADDR + 4 });
    if call && p.call(&mut c, None)?.is_none() {
        return Err("state absent in call");
    }
    let req = c
        .request(call.then_some(Mode::Cancel))
        .map_err(|_| "invalid test")?;
    os::write(p.0 .0, &req)?;
    match p.read() {
        Err("menu disconnected") => Ok(()),
        _ => Err("unexpected control response"),
    }
}
pub fn malformed(name: &str) -> Result<()> {
    let p = Pipe::connect(name)?;
    os::write(p.0 .0, &[0; MAX_MESSAGE + 1])?;
    match p.read() {
        Err("menu disconnected") => Ok(()),
        _ => Err("oversized frame was not rejected"),
    }
}
