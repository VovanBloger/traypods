//! Small native client for the already installed VHCI controller. Commands
//! are built in controller.rs. Only the service chooses the endpoint.
use super::device;
use crate::{
    controller::{Io, Op, ITEM},
    identity,
    os::{self, Handle},
    Result,
};
use alloc::{boxed::Box, vec::Vec};
use core::{
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::{
    Foundation::*, NetworkManagement::IpHelper::*, Networking::WinSock::AF_INET, System::IO::*,
};

pub struct Controller(Option<Handle>);
impl Controller {
    pub fn new() -> Self {
        Self(None)
    }
}

static QUARANTINED: AtomicBool = AtomicBool::new(false);
struct Transfer {
    event: Handle,
    ov: OVERLAPPED,
    input: Vec<u8>,
    output: Vec<u8>,
}

impl Io for Controller {
    fn settle(&mut self, _: &crate::contract::Ticket) {
        unsafe { windows_sys::Win32::System::Threading::Sleep(80) }
    }
    fn submit(&mut self, op: Op, input: &[u8], max: usize) -> Result<Vec<u8>> {
        if input.len() > 2048 || max > 4 + 256 * ITEM || QUARANTINED.load(Ordering::Acquire) {
            return Err("VHCI unavailable");
        }
        if self.0.is_none() {
            self.0 = Some(device::controller()?);
        }
        let file = self.0.as_ref().ok_or("no VHCI")?.0;
        let mut t = Box::new(Transfer {
            event: Handle::event(true)?,
            ov: OVERLAPPED::default(),
            input: input.to_vec(),
            output: vec![0; max],
        });
        t.ov.hEvent = t.event.0;
        let out = if max == 0 {
            null_mut()
        } else {
            t.output.as_mut_ptr().cast()
        };
        let mut count = 0;
        let started = unsafe {
            DeviceIoControl(
                file,
                op as u32,
                t.input.as_ptr().cast(),
                t.input.len() as u32,
                out,
                max as u32,
                null_mut(),
                &mut t.ov,
            )
        };
        if started == 0 {
            if unsafe { GetLastError() } != ERROR_IO_PENDING {
                return Err("VHCI command failed");
            }
            let timeout = if op == Op::ImportOnce { 5000 } else { 1800 };
            if os::wait(&[t.event.0], timeout) != Ok(Some(0)) {
                unsafe {
                    CancelIoEx(file, &t.ov);
                }
                if os::wait(&[t.event.0], 1200) != Ok(Some(0)) {
                    // Cancellation is asynchronous. Never release kernel-owned
                    // memory early or reuse this controller until process exit.
                    QUARANTINED.store(true, Ordering::Release);
                    core::mem::forget((self.0.take(), t));
                    return Err("VHCI cancellation pending");
                }
                return Err("VHCI timeout");
            }
        }
        os::ok(
            unsafe { GetOverlappedResult(file, &t.ov, &mut count, 0) },
            "VHCI completion",
        )?;
        if count as usize > max {
            return Err("invalid VHCI reply length");
        }
        t.output.truncate(count as usize);
        Ok(t.output)
    }
}

/// Check the *client* side of the accepted TCP connection. Only an exact
/// current, kernel-owned loopback tuple can reach the first USB/IP parser.
/// The table never leaves this function. No storage, tracing or DNS.
pub fn kernel_peer(source: u16, listener: u16) -> bool {
    let mut size = 0;
    let query = |ptr, n: &mut u32| unsafe {
        GetExtendedTcpTable(
            ptr,
            n,
            0,
            u32::from(AF_INET),
            TCP_TABLE_OWNER_PID_CONNECTIONS,
            0,
        )
    };
    if query(null_mut(), &mut size) != ERROR_INSUFFICIENT_BUFFER {
        return false;
    }
    for _ in 0..3 {
        if !(4..=4 * 1024 * 1024).contains(&size) {
            return false;
        }
        let mut table = vec![0u32; size.div_ceil(4) as usize + 96];
        size = (table.len() * 4) as u32;
        match query(table.as_mut_ptr().cast(), &mut size) {
            ERROR_SUCCESS => {
                let n = table[0] as usize;
                if n > (table.len() - 1) / 6 || 4 + 24 * n > size as usize {
                    return false;
                }
                return table[1..1 + n * 6]
                    .as_chunks::<6>()
                    .0
                    .iter()
                    .filter(|r| {
                        r[0] == MIB_TCP_STATE_ESTAB as u32
                            && identity::pair_owner(
                                [r[1], r[2], r[3], r[4], r[5]],
                                source,
                                listener,
                            )
                    })
                    .count()
                    == 1;
            }
            ERROR_INSUFFICIENT_BUFFER => continue,
            _ => break,
        }
    }
    false
}
