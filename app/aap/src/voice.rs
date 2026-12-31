//! Asynchronous SCO/eSCO USB endpoint forwarding. The OS owns HFP, the codec
//! and audio routing. We forward bytes, not PCM, without opening an audio device.
use crate::{
    usbip::{CmdSubmit, USBIP_DIR_IN},
    Result,
};
use alloc::vec::Vec;
pub(crate) const INTERRUPTED: i32 = -104;
pub(crate) const UNSUPPORTED: i32 = -95;
pub(crate) const BAD: i32 = -22;
pub(crate) const OVERFLOW: i32 = -75;
pub(crate) const FAILED: i32 = -5;
pub(crate) const BUSY: i32 = -16;
const MAX_PENDING: usize = 8;
const MAX_BYTES: usize = 16 * 1024;
const DEADLINE_MS: u64 = 500;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Channel {
    pub endpoint: u8,
    pub interval: u8,
    pub bytes: u16,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Format {
    pub input: Channel,
    pub output: Channel,
}
impl Format {
    fn channel(&self, input: bool) -> Channel {
        if input {
            self.input
        } else {
            self.output
        }
    }
    fn valid(&self) -> bool {
        [self.input, self.output].iter().all(|c| {
            (1..=15).contains(&c.endpoint)
                && (1..=1024).contains(&c.bytes)
                && (1..=16).contains(&c.interval)
        })
    }
}

/// Token is local, independent of a client's reusable sequence number. The backend
/// owns the registered buffer until completion, or until cancel() drains all I/O.
pub struct Transfer {
    pub token: u64,
    pub input: bool,
    pub lengths: Vec<u16>,
    pub data: Vec<u8>,
}
#[derive(Clone, Copy, Debug)]
pub struct Packet {
    pub offset: u32,
    pub length: u32,
    pub status: i32,
}
pub struct Completion {
    pub token: u64,
    pub status: i32,
    pub packets: Vec<Packet>,
    pub data: Vec<u8>,
}

pub trait VoiceIo {
    /// None means a disabled interface. Never synthesize a successful enable.
    fn select_alt(&mut self, alt: u8) -> Result<Option<Format>> {
        if alt == 0 {
            Ok(None)
        } else {
            Err("no voice interface")
        }
    }
    fn start_voice(&mut self, _transfer: Transfer) -> Result<()> {
        Err("voice unsupported")
    }
    fn take_voice(&mut self) -> Result<Option<Completion>> {
        Ok(None)
    }
    fn cancel_voice(&mut self, _token: u64) -> Result<()> {
        Err("voice not armed")
    }
}

struct Pending {
    token: u64,
    request: CmdSubmit,
    deadline: u64,
}
#[derive(Default)]
pub(crate) struct Voice {
    format: Option<Format>,
    alt: u8,
    serial: u64,
    pending: Vec<Pending>,
}
impl Voice {
    pub fn selected(&self) -> u8 {
        self.alt
    }
    pub fn has(&self, seq: u32) -> bool {
        self.pending.iter().any(|p| p.request.seqnum == seq)
    }
    pub fn deadline(&self) -> Option<u64> {
        self.pending.iter().map(|p| p.deadline).min()
    }
    pub fn pending(&self) -> usize {
        self.pending.len()
    }
    pub(crate) fn full(&self, direction: u32) -> bool {
        self.pending.len() >= MAX_PENDING
            && self
                .pending
                .iter()
                .filter(|p| p.request.direction == direction)
                .count()
                >= MAX_PENDING
    }

    pub fn select(
        &mut self,
        io: &mut impl VoiceIo,
        alt: u8,
        replies: &mut Vec<Vec<u8>>,
    ) -> Result<bool> {
        // SET_INTERFACE resets the pipes even when the alt stays the same.
        while let Some(p) = self.pending.last() {
            io.cancel_voice(p.token)?;
            replies.push(p.request.fail(INTERRUPTED));
            self.pending.pop();
        }
        let prev = self.alt;
        self.alt = 0;
        self.format = None;
        if prev != 0 && io.select_alt(0)?.is_some() {
            return Err("voice transport failed to stop");
        }
        if alt == 0 {
            return Ok(true);
        }
        match io.select_alt(alt) {
            Ok(Some(f)) if f.valid() => {
                self.alt = alt;
                self.format = Some(f);
                Ok(true)
            }
            _ => {
                // Only report an unsupported shape if the idle setting is verified.
                if io.select_alt(0)?.is_some() {
                    return Err("voice transport failed to stop");
                }
                Ok(false)
            }
        }
    }

    pub fn submit(
        &mut self,
        io: &mut impl VoiceIo,
        mut req: CmdSubmit,
        now: u64,
    ) -> Option<Vec<u8>> {
        let Some(format) = self.format else {
            return Some(req.fail(UNSUPPORTED));
        };
        let input = req.direction == USBIP_DIR_IN;
        let c = format.channel(input);
        if c.endpoint as u32 != req.ep
            || req.iso.is_empty()
            || req.transfer_buffer_length as usize > MAX_BYTES
        {
            return Some(req.fail(BAD));
        }
        if self.full(req.direction) {
            return Some(req.fail(BUSY));
        }
        let mut end = 0;
        for d in &req.iso {
            if d.offset < end
                || (!input && d.offset != end)
                || d.length > u32::from(c.bytes)
                || d.offset
                    .checked_add(d.length)
                    .is_none_or(|n| n > req.transfer_buffer_length)
            {
                return Some(req.fail(BAD));
            }
            end = d.offset + d.length;
        }
        if (!input && end != req.transfer_buffer_length) || end == 0 {
            return Some(req.fail(BAD));
        }
        self.serial = self.serial.wrapping_add(1).max(1);
        let token = self.serial;
        let x = Transfer {
            token,
            input,
            lengths: req.iso.iter().map(|d| d.length as u16).collect(),
            data: core::mem::take(&mut req.payload),
        };
        if io.start_voice(x).is_err() {
            return Some(req.fail(FAILED));
        }
        self.pending.push(Pending {
            token,
            request: req,
            deadline: now.saturating_add(DEADLINE_MS),
        });
        None
    }

    pub fn unlink(&mut self, io: &mut impl VoiceIo, seq: u32) -> Result<bool> {
        if let Some(pos) = self.pending.iter().position(|p| p.request.seqnum == seq) {
            io.cancel_voice(self.pending[pos].token)?;
            self.pending.swap_remove(pos);
            return Ok(true);
        }
        Ok(false)
    }

    pub fn poll(&mut self, io: &mut impl VoiceIo, now: u64, out: &mut Vec<Vec<u8>>) -> Result<()> {
        for _ in 0..2 * MAX_PENDING {
            let Some(done) = io.take_voice()? else { break };
            let Some(index) = self.pending.iter().position(|p| p.token == done.token) else {
                // Completion raced cancellation. Do not complete a reused sequence.
                continue;
            };
            let req = self.pending.swap_remove(index).request;
            out.push(finish(&req, done));
        }
        while let Some(i) = self.pending.iter().position(|p| p.deadline <= now) {
            let p = &self.pending[i];
            io.cancel_voice(p.token)?;
            out.push(p.request.fail(-110));
            self.pending.swap_remove(i);
        }
        Ok(())
    }
}
fn finish(req: &CmdSubmit, x: Completion) -> Vec<u8> {
    if x.status != 0 {
        return req.fail(x.status.min(-1));
    }
    if x.packets.len() != req.iso.len() {
        return req.fail(FAILED);
    }
    let input = req.direction == USBIP_DIR_IN;
    let mut desc = req.iso.clone();
    let mut payload = Vec::new();
    let mut total = 0;
    let mut end = 0;
    for (d, p) in desc.iter_mut().zip(x.packets) {
        d.actual_length = 0;
        d.status = 0;
        if p.status != 0 {
            d.status = p.status.min(-1) as u32;
            continue;
        }
        if p.length > d.length {
            return req.fail(OVERFLOW);
        }
        if input {
            // WinUSB offsets include per-packet padding. USB/IP sends the
            // concatenated valid bytes and the original descriptor offsets.
            if p.length > 0 {
                let Some(last) = p.offset.checked_add(p.length) else {
                    return req.fail(OVERFLOW);
                };
                if p.offset < end || last as usize > x.data.len() {
                    return req.fail(OVERFLOW);
                }
                payload.extend_from_slice(&x.data[p.offset as usize..last as usize]);
                end = last;
            }
        } else if p.length != d.length {
            return req.fail(FAILED);
        }
        d.actual_length = p.length;
        total += p.length;
    }
    let status = if desc.iter().all(|d| d.status != 0) {
        FAILED
    } else {
        0
    };
    req.reply(status, total, &payload, &desc)
}

#[cfg(test)]
mod tests;
