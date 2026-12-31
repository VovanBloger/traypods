//! Interop for the public usbip-win2 v.0.9.8.1 Win64 VHCI ABI.
//! No persistent import, no wildcard stop, no detach-all operation.
//! Verify the exact path (host, ephemeral service, random bus), then descriptor.
//! See README for the ABI reference and station/driver boundaries.
use crate::{
    contract::{Record, Ticket},
    Result,
};
use alloc::{string::ToString, vec::Vec};

pub const LOCATION: usize = 1100;
pub const ITEM: usize = LOCATION + 32;
pub const ENUM_SIZE: usize = 4 + ITEM;
pub const ATTACH_SIZE: usize = 4 + LOCATION + 20;
pub const CANCEL_SIZE: usize = 4 + LOCATION + 4;
const HOST: &[u8] = b"127.0.0.1";
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Op {
    ImportOnce = 0x0022_e018, // FILE_DEVICE_UNKNOWN / 0x806 / buffered / RW
    List = 0x0022_e008,
    StopRetry = 0x0022_e014,
}
pub trait Io {
    fn submit(&mut self, op: Op, input: &[u8], max: usize) -> Result<Vec<u8>>;
    fn settle(&mut self, t: &Ticket);
}
pub fn dword(b: &[u8], at: usize) -> Result<u32> {
    b.get(at..at + 4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or("short controller reply")
}
fn field(buf: &[u8]) -> Result<&[u8]> {
    let n = buf
        .iter()
        .position(|&b| b == 0)
        .ok_or("missing controller terminator")?;
    Ok(&buf[..n])
}
fn location(size: usize, t: &Ticket) -> Result<Vec<u8>> {
    Ticket::check(t.port, &t.bus)?;
    let mut b = vec![0; size];
    b[..4].copy_from_slice(&(size as u32).to_le_bytes());
    b[12..43].copy_from_slice(t.bus.as_bytes());
    let p = t.port.to_string();
    b[44..44 + p.len()].copy_from_slice(p.as_bytes());
    b[76..76 + HOST.len()].copy_from_slice(HOST);
    Ok(b)
}
pub fn lookup(io: &mut impl Io, r: &Record) -> Result<Option<u32>> {
    let data = io.submit(Op::List, &(ENUM_SIZE as u32).to_le_bytes(), 4 + 256 * ITEM)?;
    if dword(&data, 0)? != ENUM_SIZE as u32
        || data.len() > 4 + 256 * ITEM
        || !(data.len() - 4).is_multiple_of(ITEM)
    {
        return Err("incompatible virtual controller");
    }
    let mut found = None;
    let mut ports = [false; 257];
    let service = r.ticket.port.to_string();
    for row in data[4..].as_chunks::<ITEM>().0 {
        let port = dword(row, 0)? as usize;
        if !(1..=256).contains(&port) || ports[port] {
            return Err("ambiguous controller port");
        }
        ports[port] = true;
        if field(&row[8..40])? != r.ticket.bus.as_bytes() {
            continue;
        }
        if field(&row[40..72])? != service.as_bytes()
            || field(&row[72..1097])? != HOST
            || dword(row, LOCATION)? != 0x0001_0001
            || !matches!(dword(row, LOCATION + 4)?, 2 | 3)
            || row[LOCATION + 8..LOCATION + 10] != r.target.vid.to_le_bytes()
            || row[LOCATION + 10..LOCATION + 12] != r.target.pid.to_le_bytes()
            || found.is_some()
        {
            return Err("unexpected virtual adapter identity");
        }
        found = Some(port as u32);
    }
    Ok(found)
}
pub fn attach(io: &mut impl Io, r: &Record) -> Result<u32> {
    if lookup(io, r)?.is_some() {
        return Err("duplicate virtual adapter");
    }
    let req = location(ATTACH_SIZE, &r.ticket)?;
    let b = io.submit(Op::ImportOnce, &req, 8)?;
    if b.len() != 8 || dword(&b, 0)? != ATTACH_SIZE as u32 {
        return Err("import contract");
    }
    let port = dword(&b, 4)?;
    if !(1..=256).contains(&port) || lookup(io, r)? != Some(port) {
        return Err("missing imported device");
    }
    Ok(port)
}
fn cancel_retry(io: &mut impl Io, r: &Record) -> Result<u32> {
    let req = location(CANCEL_SIZE, &r.ticket)?;
    let reply = io.submit(Op::StopRetry, &req, CANCEL_SIZE)?;
    if reply.len() != CANCEL_SIZE
        || reply[..4] != req[..4]
        || reply[12..1104] != req[12..1104]
        || dword(&reply, 1104)? > i32::MAX as u32
    {
        return Err("cancel contract");
    }
    dword(&reply, 1104)
}
/// Fencing the pump closed the private transport. The driver's receive
/// thread detaches on EOF and may queue a delayed retry. Use only the exact
/// location, NEVER the racy port-only plugout request. A stale location or
/// an unconfirmed cleanup leaves a recovery record for the next pass.
pub fn disconnect(io: &mut impl Io, r: &Record) -> Result<()> {
    let first = lookup(io, r)?;
    let mut clear = 0;
    for _ in 0..25 {
        let cancelled = cancel_retry(io, r)?;
        io.settle(&r.ticket);
        match lookup(io, r)? {
            Some(port) if Some(port) != first => return Err("virtual endpoint moved"),
            Some(_) => clear = 0,
            None if cancelled != 0 => clear = 0,
            None => {
                clear += 1;
                if clear >= 3 && cancel_retry(io, r)? == 0 {
                    return Ok(());
                }
            }
        }
    }
    Err("virtual cleanup pending")
}
