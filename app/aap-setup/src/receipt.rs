//! Bound to one service image, pair of packages and plan. An interrupted
//! operation owns no OEM name until Windows' successful return was recorded.
use crate::{
    digest::{sha, Digest},
    pack::{HOST, PARTS},
};
use core::num::NonZeroU128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Files,
    Filter,
    Controller,
    Root,
    Service,
    Settings,
    Start,
}
pub const STEPS: [Step; 7] = [
    Step::Files,
    Step::Filter,
    Step::Controller,
    Step::Root,
    Step::Service,
    Step::Settings,
    Step::Start,
];
impl Step {
    pub fn driver(self) -> Option<usize> {
        match self {
            Self::Filter => Some(0),
            Self::Controller => Some(1),
            _ => None,
        }
    }
}
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Building = 1,
    Ready = 2,
    Returning = 3,
    AwaitingUsb = 4,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shared {
    pub upgrade: bool,
    pub original: [u32; 2],
    pub node: Digest,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Receipt {
    pub shared: Option<Shared>,
    pub id: NonZeroU128,
    pub plan: Digest,
    pub phase: Phase,
    /// Includes the step whose write-ahead intent was flushed last.
    pub count: u8,
    /// The last step may not have reached the computer yet.
    pub incomplete: bool,
    /// Exact OEM numbers issued by Windows, never inferred by a name search.
    pub published: [Option<u32>; 2],
    // Bound to this transaction and two independently verified DriverStore paths.
    // Retained after OEM removal, until final cleanup is durable.
    pub bindings: [Digest; 2],
}
const LEGACY: usize = 164;
pub const LEN: usize = 268;
const EMPTY: u32 = u32::MAX;
pub const OEM_LIMIT: u32 = 9_999_999;
impl Receipt {
    pub fn begin(id: NonZeroU128, plan: Digest) -> Self {
        Self {
            shared: None,
            id,
            plan,
            phase: Phase::Building,
            count: 0,
            incomplete: false,
            published: [None; 2],
            bindings: [[0; 32]; 2],
        }
    }
    fn valid(&self) -> bool {
        let n = usize::from(self.count);
        if self.phase == Phase::AwaitingUsb
            && !(self.incomplete && self.count == 4 && self.shared.is_none_or(|x| x.upgrade))
        {
            return false;
        }
        if let Some(x) = self.shared {
            if x.original[0] == x.original[1]
                || x.original.iter().any(|&v| v > OEM_LIMIT)
                || x.node == [0; 32]
            {
                return false;
            }
            for (i, entry) in self.published.iter().enumerate() {
                if let Some(v) = entry {
                    if (x.upgrade && x.original.contains(v)) || (!x.upgrade && *v != x.original[i])
                    {
                        return false;
                    }
                }
            }
        }
        let [a, b] = self.bindings;
        if (a == [0; 32]) != (b == [0; 32])
            || (a != [0; 32]
                && (a == b
                    || (self.phase != Phase::Returning && (n < 4 || (n == 4 && self.incomplete)))))
            || n > STEPS.len()
            || self.plan == [0; 32]
            || (n == 0 && self.incomplete)
            || (self.phase == Phase::Ready && (n != STEPS.len() || self.incomplete))
            || (self.published[0].is_some() && self.published[0] == self.published[1])
        {
            return false;
        }
        for (i, name) in self.published.iter().enumerate() {
            let step = i + 2;
            if name.is_some_and(|v| v > OEM_LIMIT)
                || name.is_some() != (n >= step && !(n == step && self.incomplete))
            {
                return false;
            }
        }
        true
    }
    pub fn encode(&self) -> Option<[u8; LEN]> {
        if !self.valid() {
            return None;
        }
        let mut data = [0u8; LEN];
        data[..8].copy_from_slice(b"TP-AIR03");
        if let Some(x) = self.shared {
            data[123] = 1 + u8::from(x.upgrade);
            data[196..200].copy_from_slice(&x.original[0].to_le_bytes());
            data[200..204].copy_from_slice(&x.original[1].to_le_bytes());
            data[204..236].copy_from_slice(&x.node);
        }
        data[8..24].copy_from_slice(&self.id.get().to_le_bytes());
        data[24..56].copy_from_slice(&self.plan);
        data[56..88].copy_from_slice(&PARTS[HOST].hash);
        data[88..120].copy_from_slice(&sha(include_bytes!("../usbip-win2.sha256"))?);
        data[120] = self.phase as u8;
        data[121] = self.count;
        data[122] = self.incomplete as u8;
        for (cell, v) in data[124..132]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(self.published)
        {
            cell.copy_from_slice(&v.unwrap_or(EMPTY).to_le_bytes());
        }
        // Corruption detection. The write authority is the protected directory.
        data[132..164].copy_from_slice(&self.bindings[0]);
        data[164..196].copy_from_slice(&self.bindings[1]);
        let digest = sha(&data[..236])?;
        data[236..].copy_from_slice(&digest);
        Some(data)
    }
    pub fn decode(raw: &[u8]) -> Option<Self> {
        if raw.len() == LEGACY {
            if &raw[..8] != b"TP-AIR01" || sha(&raw[..132])? != raw[132..] {
                return None;
            }
            // Old journals never confer permission to delete a kernel service.
            let mut upgraded = [0u8; 228];
            upgraded[..132].copy_from_slice(&raw[..132]);
            upgraded[..8].copy_from_slice(b"TP-AIR02");
            let sum = sha(&upgraded[..196])?;
            upgraded[196..].copy_from_slice(&sum);
            return Self::decode(&upgraded);
        }
        if raw.len() == 228 {
            if &raw[..8] != b"TP-AIR02" || raw[123] != 0 || sha(&raw[..196])? != raw[196..] {
                return None;
            }
            let mut next = [0u8; LEN];
            next[..196].copy_from_slice(&raw[..196]);
            next[..8].copy_from_slice(b"TP-AIR03");
            let sum = sha(&next[..236])?;
            next[236..].copy_from_slice(&sum);
            return Self::decode(&next);
        }
        if raw.len() != LEN {
            return None;
        }
        let phase = match raw[120] {
            1 => Phase::Building,
            2 => Phase::Ready,
            3 => Phase::Returning,
            4 => Phase::AwaitingUsb,
            _ => return None,
        };
        let mut published = [None; 2];
        for (v, cell) in published.iter_mut().zip(raw[124..132].as_chunks::<4>().0) {
            let n = u32::from_le_bytes(*cell);
            *v = (n != EMPTY).then_some(n);
        }
        let r = Self {
            shared: match raw[123] {
                0 => None,
                1 | 2 => Some(Shared {
                    upgrade: raw[123] == 2,
                    original: [
                        u32::from_le_bytes(raw[196..200].try_into().ok()?),
                        u32::from_le_bytes(raw[200..204].try_into().ok()?),
                    ],
                    node: raw[204..236].try_into().ok()?,
                }),
                _ => return None,
            },
            id: NonZeroU128::new(u128::from_le_bytes(raw[8..24].try_into().ok()?))?,
            plan: raw[24..56].try_into().ok()?,
            phase,
            count: raw[121],
            incomplete: raw[122] != 0,
            published,
            bindings: [
                raw[132..164].try_into().ok()?,
                raw[164..196].try_into().ok()?,
            ],
        };
        (r.encode()? == raw).then_some(r)
    }
}
