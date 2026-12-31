//! AAP packets for a single, already connected pair. The WPods service
//! wraps incoming packets in one byte of framing. A registered MagicAAP
//! interface delivers raw AAP packets and has a sequential read/write queue.
use super::super::{windows::DeviceIo, Subscribe};
use super::{Failure, Mode, Reading, Result, Shared};
use crate::os::Stop;
use core::ptr::null_mut;
use windows_sys::Win32::{
    Storage::FileSystem::{ReadFile, WriteFile},
    System::Pipes::PeekNamedPipe,
};

pub(super) const LIMIT: usize = 1692;
const FEATURE_FLAGS: &[u8] = &[4, 0, 4, 0, 0x4d, 0, 0xff, 0, 0, 0, 0, 0, 0, 0];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Framing {
    Direct,
    Service,
}

pub(super) fn write(io: &DeviceIo, stop: &Stop, b: &[u8]) -> Result<()> {
    let n = io.transfer(&stop.shorter(800), |h, ov| unsafe {
        WriteFile(h, b.as_ptr(), b.len() as u32, null_mut(), ov)
    });
    if n != Some(b.len()) {
        return Err(Failure::Gone);
    }
    Ok(())
}
pub(super) fn read<'a>(io: &DeviceIo, stop: &Stop, b: &'a mut [u8; LIMIT]) -> Result<&'a [u8]> {
    let n = io
        .transfer(stop, |h, ov| unsafe {
            ReadFile(h, b.as_mut_ptr(), LIMIT as u32, null_mut(), ov)
        })
        .ok_or(Failure::NoReply)?;
    b.get(..n).ok_or(Failure::Invalid)
}
fn pending(io: &DeviceIo) -> Result<bool> {
    let mut bytes = 0;
    if unsafe { PeekNamedPipe(io.0 .0, null_mut(), 0, null_mut(), &mut bytes, null_mut()) } == 0 {
        return Err(Failure::Gone);
    }
    Ok(bytes != 0)
}

fn payload(frame: Framing, msg: &[u8]) -> Result<Option<&[u8]>> {
    if frame == Framing::Direct {
        return Ok(Some(msg));
    }
    match msg {
        [0, data @ ..] if !data.is_empty() => Ok(Some(data)),
        [1, _, _, _, _] => Err(Failure::Gone),
        [3, 1] | [4, 1, ..] | [5, ..] => Err(Failure::Busy),
        [3, 0] | [4, 0 | 2, _, _, _, _, _, _, _] => Ok(None),
        _ => Err(Failure::Invalid),
    }
}
fn reading(packet: &[u8]) -> Result<Option<Reading>> {
    match packet {
        [4, 0, 4, 0, 9, 0, 13, m, 0, 0, 0] => Reading::decode(*m).map(Some).ok_or(Failure::Invalid),
        [4, 0, 4, 0, 9, 0, 13, ..] => Err(Failure::Invalid),
        _ => Ok(None),
    }
}
fn report(frame: Framing, msg: &[u8]) -> Result<Option<Reading>> {
    match payload(frame, msg)? {
        Some(p) => reading(p),
        None => Ok(None),
    }
}
pub(super) fn exchange(
    io: &DeviceIo,
    frame: Framing,
    shared: &Shared,
    same: &impl Fn() -> bool,
) -> Result<Mode> {
    let mut buf = [0; LIMIT];
    let initial = shared.stop.shorter(10_000);
    write(io, &initial, Subscribe::Hello.bytes())?;
    let mut early = None;
    if frame == Framing::Service {
        // Some devices send a normal AAP report instead of a separate
        // handshake reply. Preserve a valid early mode until subscribed.
        for i in 0..32 {
            let msg = read(io, &initial, &mut buf)?;
            if let Some(packet) = payload(frame, msg)? {
                early = reading(packet)?;
                if matches!(packet, [0, 0, 4, 0, 2, 0, ..] | [4, 0, 4, 0, _, _, ..]) {
                    break;
                }
            }
            if i == 31 {
                return Err(Failure::Invalid);
            }
        }
        if !initial.sleep(100) {
            return Err(Failure::Gone);
        }
        write(io, &initial, FEATURE_FLAGS)?;
    }
    write(io, &initial, Subscribe::Notifications.bytes())?;
    if let Some(value) = early {
        shared.report(value);
    }
    // A device may be slow to send the first settings report. The wait is
    // cancellable and never blocks the UI or starts a second connection.
    let first = shared.stop.shorter(36_000);
    for _ in 0..256 {
        if shared.stop.stopped() {
            return Err(Failure::Gone);
        }
        let ready = shared.current().is_some();
        // Process queued reports in order before acting on a choice.
        if !ready || (frame == Framing::Service && pending(io)?) {
            let wait = if ready { &shared.stop } else { &first };
            if let Some(value) = report(frame, read(io, wait, &mut buf)?)? {
                shared.report(value);
            }
        } else if let Some(wanted) = shared.requested() {
            if !same() {
                return Err(Failure::Gone);
            }
            if shared.current() == Some(Reading::Known(wanted)) {
                return Ok(wanted);
            }
            let ack = shared.stop.shorter(3000);
            let command = [4, 0, 4, 0, 9, 0, 13, wanted as u8, 0, 0, 0];
            write(io, &ack, &command)?;
            for _ in 0..64 {
                let value = report(frame, read(io, &ack, &mut buf)?)?;
                if value == Some(Reading::Known(wanted)) {
                    return Ok(wanted);
                }
            }
            return Err(Failure::NoReply);
        } else {
            // Cancel and reap the outstanding read on selection *before*
            // writing. Never queue a write behind a sequential driver read.
            match read(io, &shared.waiting, &mut buf) {
                Ok(msg) => {
                    if let Some(value) = report(frame, msg)? {
                        shared.report(value);
                    }
                }
                Err(_) if shared.requested().is_some() && shared.waiting.stopped() => {}
                Err(e) => return Err(e),
            }
        }
    }
    Err(Failure::Invalid)
}
