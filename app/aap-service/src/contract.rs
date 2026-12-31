//! Strict, fixed vocabulary. The only authority for the adapter and allowed
//! headsets is the service's administrator-owned provisioned record.
use crate::{os, Result};
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use core::{fmt::Write, num::NonZeroU64};
use traypods_aap::order::Pair;

pub const LIMIT: usize = 4096;
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Driver {
    pub inf: String,
    pub section: String,
    pub service: String,
    pub version: u64,
}
impl Driver {
    pub fn pack(&self) -> String {
        format!(
            "{}|{}|{}|{:016x}",
            self.inf, self.section, self.service, self.version
        )
    }
    pub fn parse(s: &str) -> Result<Self> {
        let mut parts = s.split('|');
        let inf = parts.next().ok_or("inf")?;
        let section = parts.next().ok_or("section")?;
        let service = parts.next().ok_or("service")?;
        let ver = parts.next().ok_or("version")?;
        if parts.next().is_some()
            || ver.len() != 16
            || !inf.ends_with(".inf")
            || inf.len() <= 4
            || inf.len() > 100
            || !inf[..inf.len() - 4]
                .bytes()
                .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'_' || v == b'-')
            || ![section, service].iter().all(|s| {
                !s.is_empty()
                    && s.len() <= 128
                    && s.bytes()
                        .all(|v| v.is_ascii_alphanumeric() || b"_.$-".contains(&v))
            })
        {
            return Err("driver syntax");
        }
        let version = u64::from_str_radix(ver, 16).map_err(|_| "driver version")?;
        let d = Self {
            inf: inf.into(),
            section: section.into(),
            service: service.into(),
            version,
        };
        if version == 0 || d.pack() != s {
            return Err("driver canonical");
        }
        Ok(d)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Target {
    pub instance: String,
    pub container: u128,
    pub parent: String,
    pub vid: u16,
    pub pid: u16,
    pub interface: u128,
    pub original: Driver,
    pub bridge: Driver,
}
fn node(s: &str) -> bool {
    (4..200).contains(&s.len())
        && s.bytes()
            .all(|v| v.is_ascii_uppercase() || v.is_ascii_digit() || br"\&_.-".contains(&v))
        && s.split('\\').count() == 3
        && !s.split('\\').any(str::is_empty)
}
fn guid(s: &str) -> Result<u128> {
    let v = u128::from_str_radix(s, 16).map_err(|_| "guid")?;
    if s != format!("{v:032x}") || v == 0 || v == u128::MAX {
        return Err("invalid guid");
    }
    Ok(v)
}
type Lines<'a> = core::str::SplitTerminator<'a, char>;
fn next<'a>(lines: &mut Lines<'a>, name: &str) -> Result<&'a str> {
    lines
        .next()
        .and_then(|x| x.strip_prefix(name))
        .ok_or("record field")
}
// The hub publishes this interface for a whole USB device. Composite
// functions require their own reversible interface registration.
pub const HUB_INTERFACE: u128 = 0xa5dcbf10_6530_11d2_901f_00c04fb951ed;
impl Target {
    pub fn inbox(&self) -> bool {
        self.bridge.inf == "winusb.inf"
    }

    fn pack(&self) -> String {
        format!("instance={}\ncontainer={:032x}\nparent={}\ninterface={:032x}\noriginal={}\nbridge={}\n",
            self.instance,self.container,self.parent,self.interface,self.original.pack(),self.bridge.pack())
    }
    fn parse(t: &mut Lines<'_>) -> Result<Self> {
        let instance = next(t, "instance=")?;
        let container = guid(next(t, "container=")?)?;
        let parent = next(t, "parent=")?;
        let interface = guid(next(t, "interface=")?)?;
        let original = Driver::parse(next(t, "original=")?)?;
        let bridge = Driver::parse(next(t, "bridge=")?)?;
        if !node(instance)
            || !node(parent)
            || !parent.starts_with("USB\\")
            || !instance.starts_with("USB\\VID_")
            || instance.len() < 23
            || instance.get(12..17) != Some("&PID_")
            || !matches!(instance.as_bytes()[21], b'\\' | b'&')
            || instance == parent
            || !matches!(original.service.as_str(), "bthusb" | "ibtusb")
            || bridge.service != "winusb"
            || original.inf == bridge.inf
            || original.inf == "winusb.inf"
            || if bridge.inf == "winusb.inf" {
                bridge.section != "WINUSB"
                    || interface != HUB_INTERFACE
                    || instance.as_bytes()[21] != b'\\'
                    || !matches!(
                        parent.split('\\').nth(1),
                        Some("ROOT_HUB" | "ROOT_HUB20" | "ROOT_HUB30")
                    )
            } else {
                !(8..=17).contains(&bridge.inf.len())
                    || !bridge.inf.starts_with("oem")
                    || !bridge.inf[3..bridge.inf.len() - 4]
                        .bytes()
                        .all(|b| b.is_ascii_digit())
            }
        {
            return Err("not an eligible USB Bluetooth fixture");
        }
        let vid = u16::from_str_radix(&instance[8..12], 16).map_err(|_| "VID")?;
        let pid = u16::from_str_radix(&instance[17..21], 16).map_err(|_| "PID")?;
        if vid == 0 || pid == 0 {
            return Err("zero USB id");
        }
        Ok(Self {
            instance: instance.into(),
            container,
            parent: parent.into(),
            interface,
            vid,
            pid,
            original,
            bridge,
        })
    }
}
#[derive(Clone)]
pub struct Profile {
    pub target: Target,
    pub sid: String,
    pub pairs: Vec<(u64, u16)>,
}
impl Profile {
    pub fn allowed(&self) -> Result<Vec<Pair>> {
        self.pairs
            .iter()
            .map(|&(addr, model)| Pair::new(addr, model).ok_or("airpods id"))
            .collect()
    }
    pub fn pack(&self) -> String {
        let mut s = format!("TP-AAP-1\n{}sid={}\n", self.target.pack(), self.sid);
        for &(addr, model) in &self.pairs {
            let _ = writeln!(s, "headset={addr:012x}/{model:04x}");
        }
        s
    }
    pub fn parse(s: &str) -> Result<Self> {
        if s.len() > LIMIT || !s.is_ascii() {
            return Err("provision length");
        }
        let mut t = s.split_terminator('\n');
        if t.next() != Some("TP-AAP-1") {
            return Err("provision version");
        }
        let target = Target::parse(&mut t)?;
        let sid = next(&mut t, "sid=")?;
        let parts = sid
            .strip_prefix("S-1-5-21-")
            .or_else(|| sid.strip_prefix("S-1-12-1-"))
            .ok_or("user principal")?;
        if parts.split('-').count() != 4 || !os::valid_sid(sid) {
            return Err("user SID");
        }
        let mut pairs = Vec::new();
        for row in t {
            let (a, b) = row
                .strip_prefix("headset=")
                .and_then(|s| s.split_once('/'))
                .ok_or("allow list")?;
            let addr = u64::from_str_radix(a, 16).map_err(|_| "headset identity")?;
            let pid = u16::from_str_radix(b, 16).map_err(|_| "headset model")?;
            if Pair::new(addr, pid).is_none()
                || pairs.len() >= 8
                || pairs.iter().any(|&(v, _)| v == addr)
            {
                return Err("pair rejected");
            }
            pairs.push((addr, pid));
        }
        let p = Self {
            sid: sid.to_string(),
            target,
            pairs,
        };
        if p.pairs.is_empty() || p.pack() != s {
            return Err("noncanonical provision");
        }
        Ok(p)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ticket {
    pub port: u16,
    pub bus: String,
}
impl Ticket {
    pub fn new(port: u16) -> Result<Self> {
        let mut bus = String::from("T");
        for b in os::random::<15>()? {
            let _ = write!(bus, "{b:02x}");
        }
        Self::check(port, &bus)
    }
    pub fn check(port: u16, bus: &str) -> Result<Self> {
        if port < 1024
            || bus.len() != 31
            || !bus.starts_with('T')
            || !bus[1..]
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err("ticket");
        }
        Ok(Self {
            port,
            bus: bus.into(),
        })
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Phase {
    Claim,
    Live,
    Return,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub phase: Phase,
    pub target: Target,
    pub ticket: Ticket,
    pub serial: NonZeroU64,
    pub worker: os::ProcessRef,
}
// Detect torn writes. Access control comes from the protected state store.
fn checksum(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &v in data {
        c ^= u32::from(v);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(c & 1)));
        }
    }
    !c
}
impl Record {
    // Same owner, same physical instance and same recovery package. Only
    // these forward transitions are allowed, never re-arm an old lease.
    pub fn successor(&self, phase: Phase) -> Result<Self> {
        if !self.target.inbox()
            || !matches!(
                (&self.phase, &phase),
                (Phase::Claim, Phase::Live | Phase::Return) | (Phase::Live, Phase::Return)
            )
        {
            return Err("invalid return phase");
        }
        Ok(Self {
            phase,
            ..self.clone()
        })
    }
    pub fn pack(&self) -> Vec<u8> {
        let mut bytes = format!(
            "{}\n{}port={}\nbus={}\nserial={:016x}\nworker={}/{:016x}\n",
            match (self.target.inbox(), &self.phase) {
                (false, _) => "TP-RETURN-2",
                (_, Phase::Claim) => "TP-RETURN-3/claim",
                (_, Phase::Live) => "TP-RETURN-3/live",
                (_, Phase::Return) => "TP-RETURN-3/return",
            },
            self.target.pack(),
            self.ticket.port,
            self.ticket.bus,
            self.serial,
            self.worker.pid,
            self.worker.created
        )
        .into_bytes();
        bytes.extend(checksum(&bytes).to_le_bytes());
        bytes
    }
    pub fn parse(v: &[u8]) -> Result<Self> {
        if !(16..=LIMIT).contains(&v.len()) {
            return Err("journal length");
        }
        let (data, sum) = v.split_at(v.len() - 4);
        if checksum(data).to_le_bytes() != sum {
            return Err("journal checksum");
        }
        let text = core::str::from_utf8(data).map_err(|_| "journal encoding")?;
        let mut t = text.split_terminator('\n');
        if !text.is_ascii() {
            return Err("journal encoding");
        }
        let header = t.next();
        let target = Target::parse(&mut t)?;
        let phase = match (target.inbox(), header) {
            (false, Some("TP-RETURN-2")) | (true, Some("TP-RETURN-3/claim")) => Phase::Claim,
            (true, Some("TP-RETURN-3/live")) => Phase::Live,
            (true, Some("TP-RETURN-3/return")) => Phase::Return,
            _ => return Err("journal version"),
        };
        let port = next(&mut t, "port=")?.parse().map_err(|_| "journal port")?;
        let ticket = Ticket::check(port, next(&mut t, "bus=")?)?;
        let serial = u64::from_str_radix(next(&mut t, "serial=")?, 16)
            .ok()
            .and_then(NonZeroU64::new)
            .ok_or("journal identity")?;
        let (pid, created) = next(&mut t, "worker=")?
            .split_once('/')
            .ok_or("worker identity")?;
        let worker = os::ProcessRef {
            pid: pid.parse().map_err(|_| "worker pid")?,
            created: u64::from_str_radix(created, 16).map_err(|_| "worker start time")?,
        };
        if worker.pid <= 4 || worker.created == 0 {
            return Err("invalid worker");
        }
        let r = Self {
            phase,
            target,
            ticket,
            serial,
            worker,
        };
        if v != r.pack() {
            return Err("journal mismatch");
        }
        Ok(r)
    }
}
