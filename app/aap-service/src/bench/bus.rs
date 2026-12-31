//! Independent VHCI endpoint for the bench. Only a synthetic socket exists.
//! Decode raw Win64 requests at the boundary, then issue USB/IP transactions.
use crate::{
    contract::Ticket,
    controller::{Io, Op},
    net::Socket,
    os, Result,
};
use alloc::{string::ToString, vec::Vec};
use traypods_aap::lab::{fixture_alt, fixture_batch, fixture_read, fixture_verify};

const PORT: u32 = 7;
fn word(v: &[u8], i: usize) -> u32 {
    u32::from_be_bytes(v[i..i + 4].try_into().unwrap())
}
fn terminated(v: &[u8]) -> Result<&str> {
    let n = v.iter().position(|b| *b == 0).ok_or("unbounded field")?;
    if v[n..].iter().any(|b| *b != 0) {
        return Err("dirty padding");
    }
    core::str::from_utf8(&v[..n]).map_err(|_| "controller text")
}
fn request(v: &[u8]) -> Result<Ticket> {
    if v.len() < 1104
        || v[4..12] != [0; 8]
        || terminated(&v[76..1101])? != "127.0.0.1"
        || v[1101..].iter().any(|b| *b != 0)
    {
        return Err("not a private destination");
    }
    Ticket::check(
        terminated(&v[44..76])?
            .parse()
            .map_err(|_| "fixture port")?,
        terminated(&v[12..44])?,
    )
}
#[derive(Default)]
pub struct Bus {
    pub tcp: Option<Socket>,
    pub attached: Option<Ticket>,
    pub imports: usize,
    pub retry: Option<Ticket>,
    pub ejects: usize,
    pub fail_reply: bool,
    pub wrong_bus_attempts: usize,
}
fn open(t: &Ticket) -> Result<Socket> {
    let mut req = [0u8; 40];
    req[..4].copy_from_slice(&[1, 17, 128, 3]);
    req[8..39].copy_from_slice(t.bus.as_bytes());
    // A request to list devices and one stale ticket must not consume the grant.
    for first in [true, false] {
        let probe = Socket::connect(t.port)?;
        let mut bad = req;
        if first {
            bad[3] = 5;
        } else {
            bad[16] = b'G';
        }
        probe.write(&bad)?;
        let mut leaked = [0; 1];
        let start = os::tick();
        if probe.read_exact(&mut leaked, start + 1000).is_ok() || os::tick() - start >= 1000 {
            return Err("unexpected import admission");
        }
    }
    let s = Socket::connect(t.port)?;
    s.write(&req[..5])?;
    s.write(&req[5..])?;
    let mut r = [0; 320];
    s.read_exact(&mut r, os::tick() + 3000)?;
    if r[..8] != [1, 17, 0, 3, 0, 0, 0, 0]
        || r[264..296] != req[8..]
        || word(&r, 296) != 1
        || word(&r, 300) != 1
        || word(&r, 304) != 2
        || r[308..312] != [0x12, 0x34, 0x70, 1]
        || r[314..320] != [0xe0, 1, 1, 1, 1, 2]
    {
        return Err("malformed USB/IP import");
    }
    Ok(s)
}
impl Io for Bus {
    fn settle(&mut self, t: &Ticket) {
        // The worker side closed its private connection. Mimic the kernel
        // driver's asynchronous unplug and one queued reconnection.
        if self.attached.as_ref() == Some(t) {
            self.retry = self.attached.take();
            self.tcp = None;
            self.ejects += 1;
        }
    }
    fn submit(&mut self, op: Op, b: &[u8], output: usize) -> Result<Vec<u8>> {
        let declared = u32::from_le_bytes(b.get(..4).ok_or("short request")?.try_into().unwrap());
        match (op as u32, declared, b.len(), output) {
            (0x22e008, 1136, 4, cap) if cap >= 1136 => {
                let mut reply = b.to_vec();
                if let Some(t) = self.attached.as_ref() {
                    let mut row = [0u8; 1132];
                    row[..4].copy_from_slice(&PORT.to_le_bytes());
                    row[8..39].copy_from_slice(t.bus.as_bytes());
                    let port = t.port.to_string();
                    row[40..40 + port.len()].copy_from_slice(port.as_bytes());
                    row[72..81].copy_from_slice(b"127.0.0.1");
                    row[1100..1112].copy_from_slice(&[1, 0, 1, 0, 2, 0, 0, 0, 52, 18, 1, 112]);
                    reply.extend(row);
                }
                Ok(reply)
            }
            (0x22e018, 1124, 1124, 8) if self.attached.is_none() => {
                let t = request(b)?;
                let s = open(&t)?;
                self.wrong_bus_attempts += 2;
                self.attached = Some(t);
                self.tcp = Some(s);
                self.imports += 1;
                if self.fail_reply {
                    return Err("fixture lost response");
                }
                let mut reply = b[..4].to_vec();
                reply.extend(PORT.to_le_bytes());
                Ok(reply)
            }
            (0x22e014, 1108, 1108, 1108) => {
                let t = request(b)?;
                let mut reply = b.to_vec();
                if self.retry.as_ref() == Some(&t) {
                    self.retry = None;
                    reply[1104..1108].copy_from_slice(&1u32.to_le_bytes());
                }
                Ok(reply)
            }
            _ => Err("unsupported VHCI operation"),
        }
    }
}
fn response_len(frame: &[u8]) -> Result<usize> {
    if frame.len() < 48 {
        return Err("short USB reply header");
    }
    if word(frame, 0) != 3 || word(frame, 20) != 0 {
        return Err("negative USB return");
    }
    let count = word(frame, 32);
    let iso = if count == u32::MAX { 0 } else { count as usize };
    let seq = word(frame, 4);
    let read = if seq >= 1000 {
        matches!((seq - 1000) % 32, 0 | 2..=9)
    } else {
        seq != 40 && seq != 41
    };
    let n = if read { word(frame, 24) as usize } else { 0 };
    if n > 65536 || iso > 128 {
        return Err("return framing");
    }
    Ok(48 + n + 16 * iso)
}
pub fn response(s: &Socket) -> Result<Vec<u8>> {
    let mut frame = vec![0; 48];
    let until = os::tick() + 3000;
    s.read_exact(&mut frame, until)?;
    let length = response_len(&frame)?;
    frame.resize(length, 0);
    s.read_exact(&mut frame[48..], until)?;
    Ok(frame)
}
fn control(s: &Socket, seq: u32, kind: u8, n: u16) -> Result<Vec<u8>> {
    let mut b = fixture_read(seq, 0);
    b[24..28].copy_from_slice(&u32::from(n).to_be_bytes());
    b[40..46].copy_from_slice(&[0x80, 6, 0, kind, 0, 0]);
    b[46..].copy_from_slice(&n.to_le_bytes());
    s.write(&b)?;
    let p = response(s)?;
    if word(&p, 4) != seq {
        return Err("control correlation");
    }
    Ok(p[48..].to_vec())
}
pub fn enumerate(s: &Socket) -> Result<()> {
    let first = control(s, 10, 1, 8)?;
    let full = control(s, 11, 1, 18)?;
    if first.len() != 8 || full.len() != 18 || first != full[..8] || full[8..12] != [52, 18, 1, 112]
    {
        return Err("device descriptor");
    }
    let header = control(s, 12, 2, 9)?;
    if header.len() != 9 || header[4] != 2 {
        return Err("configuration header");
    }
    let n = u16::from_le_bytes([header[2], header[3]]);
    let cfg = control(s, 13, 2, n)?;
    if cfg.len() != n as usize || n != 177 || cfg[..9] != header {
        return Err("configuration length");
    }
    let mut ep = Vec::new();
    let mut alt = Vec::new();
    let mut i = 0;
    while i < cfg.len() {
        let len = cfg[i] as usize;
        if len < 2 || i + len > cfg.len() {
            return Err("descriptor offsets");
        }
        match (cfg[i + 1], len) {
            (2, 9) if i == 0 => {}
            (4, 9) if cfg[i + 5..i + 8] == [0xe0, 1, 1] => alt.push((cfg[i + 2], cfg[i + 3])),
            (5, 7) => ep.push(cfg[i + 2]),
            _ => return Err("interface"),
        }
        i += len;
    }
    if alt != [(0, 0), (1, 0), (1, 1), (1, 2), (1, 3), (1, 4), (1, 5)]
        || ep.len() != 15
        || ep[..3] != [0x81, 0x82, 2]
        || ep[3..].as_chunks::<2>().0.iter().any(|a| a != &[0x83, 3])
    {
        return Err("Bluetooth endpoints");
    }
    let reads = (20..29)
        .flat_map(|seq| fixture_read(seq, 1))
        .collect::<Vec<_>>();
    s.write(&reads)?;
    for k in 20..29 {
        let f = response(s)?;
        if word(&f, 4) != k || f.len() < 54 || (k == 20 && f.get(57) != Some(&7)) {
            return Err("host HCI enumeration");
        }
    }
    Ok(())
}
pub fn voice(s: &Socket, start: bool) -> Result<()> {
    let seq = if start { 40 } else { 41 };
    s.write(&fixture_alt(seq, if start { 2 } else { 0 }))?;
    if word(&response(s)?, 4) != seq {
        return Err("SCO alternate setting");
    }
    Ok(())
}
fn send_tick(s: &Socket, idx: usize) -> Result<()> {
    let batch = fixture_batch(idx, true);
    let split = (13 + idx * 37) % batch.len();
    s.write(&batch[..split])?;
    s.write(&batch[split..])?;
    Ok(())
}
pub fn traffic(s: &Socket, idx: usize) -> Result<()> {
    send_tick(s, idx)?;
    let mut replies = (0..14).map(|_| response(s)).collect::<Result<Vec<_>>>()?;
    replies.sort_by_key(|b| word(b, 4));
    fixture_verify(&replies, idx, true)?;
    Ok(())
}

/// The paced receiver drains a burst with as few socket calls as possible.
/// The stress path above separately stresses exact, fragmented reads.
pub fn paced(s: &Socket, idx: usize) -> Result<()> {
    send_tick(s, idx)?;
    let deadline = os::tick() + 3000;
    let mut bytes = [0u8; 8192];
    let (mut at, mut n) = (0, 0);
    let mut frames = Vec::with_capacity(14);
    while frames.len() < 14 {
        if n - at < 48 {
            n += s.sample_read(&mut bytes[n..], deadline)?;
            continue;
        }
        let end = at + response_len(&bytes[at..n])?;
        if end > bytes.len() {
            return Err("burst too long");
        }
        while n < end {
            n += s.sample_read(&mut bytes[n..], deadline)?;
        }
        frames.push(bytes[at..end].to_vec());
        at = end;
    }
    if n != at {
        return Err("unexpected extra response");
    }
    frames.sort_unstable_by_key(|v| word(v, 4));
    fixture_verify(&frames, idx, true)?;
    Ok(())
}
