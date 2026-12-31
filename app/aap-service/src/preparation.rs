//! Local-only setup. No registry writes, installation actions or Bluetooth sockets.
use crate::contract::{Driver, Profile, HUB_INTERFACE};
use crate::Result;
use alloc::{string::String, vec::Vec};
use traypods_aap::order::Pair;

const STEREO: &str = r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}_VID&0001004C_PID&";

fn model(pid: u16) -> Option<&'static str> {
    Some(match pid {
        0x200a => "AirPods Max",
        0x201f => "AirPods Max (USB-C)",
        0x202d => "AirPods Max 2",
        0x200e => "AirPods Pro",
        0x2014 => "AirPods Pro 2",
        0x2024 => "AirPods Pro 2 (USB-C)",
        0x2027 => "AirPods Pro 3",
        0x201b => "AirPods 4 (ANC)",
        _ => return None,
    })
}

/// Use the exact Apple A2DP instance, never a friendly name or a BLE advertisement.
pub fn stereo(node: &str) -> Option<(u64, u16)> {
    if node.len() >= 200 || !node.is_ascii() {
        return None;
    }
    let normalized = node.to_ascii_uppercase();
    let (pid, path) = normalized.strip_prefix(STEREO)?.split_once('\\')?;
    let (prefix, tail) = path.rsplit_once('&')?;
    let (address, tag) = tail.split_once("_C")?;
    if pid.len() != 4
        || address.len() != 12
        || tag.len() != 8
        || prefix.is_empty()
        || !prefix.bytes().all(|b| b.is_ascii_hexdigit() || b == b'&')
        || prefix.split('&').any(str::is_empty)
        || ![pid, address, tag]
            .iter()
            .all(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return None;
    }
    let addr = u64::from_str_radix(address, 16).ok()?;
    let pid = u16::from_str_radix(pid, 16).ok()?;
    Pair::new(addr, pid)?;
    model(pid)?;
    Some((addr, pid))
}

pub struct Radio {
    pub instance: String,
    pub parent: String,
    pub container: u128,
    pub inf: String,
    pub section: String,
    pub service: String,
    pub version: u64,
    pub winusb: u64,
}

/// All identity fields are local. Do not display or persist the serialized plan.
pub struct Choice {
    profile: Profile,
    endpoint: String,
}
impl Choice {
    pub fn build(r: Radio, endpoint: &str, sid: &str) -> Result<Self> {
        let (address, pid) = stereo(endpoint).ok_or("unsupported Apple stereo endpoint")?;
        let instance = r.instance.to_ascii_uppercase();
        let parent = r.parent.to_ascii_uppercase();
        if ![
            instance.as_str(),
            parent.as_str(),
            sid,
            &r.inf,
            &r.section,
            &r.service,
        ]
        .iter()
        .all(|s| {
            s.len() < 200 && s.is_ascii() && !s.bytes().any(|b| b.is_ascii_control() || b == b'|')
        }) {
            return Err("malformed setup fields");
        }
        let original = Driver {
            inf: r.inf.to_ascii_lowercase(),
            section: r.section,
            service: r.service.to_ascii_lowercase(),
            version: r.version,
        };
        let serialized=format!(
            "TP-AAP-1\ninstance={instance}\ncontainer={:032x}\nparent={parent}\ninterface={HUB_INTERFACE:032x}\noriginal={}\nbridge=winusb.inf|WINUSB|winusb|{:016x}\nsid={sid}\nheadset={address:012x}/{pid:04x}\n",
            r.container,original.pack(),r.winusb);
        let profile = Profile::parse(&serialized)?;
        Ok(Self {
            profile,
            endpoint: endpoint.to_ascii_uppercase(),
        })
    }
    /// Bind a local review to the actual stereo devnode. Do not log this value.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }
    pub fn plan(&self) -> Vec<u8> {
        self.profile.pack().into_bytes()
    }
    pub fn label(&self) -> String {
        let (addr, pid) = self.profile.pairs[0];
        format!(
            "{} · …{:04X}\n{}",
            model(pid).unwrap_or("AirPods"),
            addr & 0xffff,
            self.profile.target.instance
        )
    }
    pub fn same(&self, other: &Self) -> bool {
        self.endpoint == other.endpoint
            && self.profile.target == other.profile.target
            && self.profile.pairs == other.profile.pairs
            && self.profile.sid == other.profile.sid
    }
}

#[derive(Default)]
pub struct Inventory(Vec<Choice>);
impl Inventory {
    pub fn add(&mut self, c: Choice) -> Result<()> {
        if self.0.len() >= 8
            || self.0.iter().any(|x| {
                x.profile.pairs[0].0 == c.profile.pairs[0].0
                    || x.label() == c.label()
                    || (x.profile.target.instance == c.profile.target.instance
                        && x.profile.target != c.profile.target)
            })
        {
            return Err("ambiguous inventory");
        }
        self.0.push(c);
        Ok(())
    }
    pub fn choices(&self) -> &[Choice] {
        &self.0
    }
    pub fn selected(&self, index: Option<usize>) -> Option<&Choice> {
        self.0.get(index?)
    }
    pub fn refresh(&self, selected: &Choice) -> Result<Vec<u8>> {
        self.0
            .iter()
            .find(|x| x.same(selected))
            .map(Choice::plan)
            .ok_or("selection changed")
    }
}
