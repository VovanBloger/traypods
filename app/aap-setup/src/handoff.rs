//! A local selector for the elevated review dialog, never permission to install.
//! No paths, profiles, radio identifiers or commands are accepted from a caller.
use crate::{
    digest::{sha, Digest},
    engine::{Fault, Res},
    pack::SEAL,
};
use alloc::{string::String, vec::Vec};
use traypods_aap_service::preparation::{Choice, Inventory};

const PREFIX: &str = "--review-v1=";
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Review(Digest);

impl Review {
    pub fn new(data: &[u8], row: Option<&Choice>) -> Res<Self> {
        // Separate file and automatic origins even if the plan bytes coincide.
        // The A2DP node can change without changing the pair address.
        let mut bytes = Vec::from(SEAL);
        bytes.push(u8::from(row.is_some()));
        if let Some(c) = row {
            bytes.extend_from_slice(c.endpoint().as_bytes());
        }
        bytes.push(0);
        bytes.extend_from_slice(data);
        sha(&bytes).map(Self).ok_or(Fault::Trust)
    }
    pub fn argument(self) -> String {
        use core::fmt::Write;
        let mut s = String::with_capacity(PREFIX.len() + 64);
        s.push_str(PREFIX);
        for b in self.0 {
            let _ = write!(s, "{b:02x}");
        }
        s
    }
    pub fn parse(input: &[u8]) -> Option<Self> {
        let hex = input.strip_prefix(PREFIX.as_bytes())?;
        if hex.len() != 64 {
            return None;
        }
        let digit = |v: u8| match v {
            b'0'..=b'9' => Some(v - b'0'),
            b'a'..=b'f' => Some(v - b'a' + 10),
            _ => None,
        };
        let mut hash = [0; 32];
        for (b, x) in hash.iter_mut().zip(hex.as_chunks::<2>().0) {
            *b = (digit(x[0])? << 4) | digit(x[1])?;
        }
        Some(Self(hash))
    }
    pub fn require_manual(self, bytes: &[u8]) -> Res<()> {
        if self == Self::new(bytes, None)? {
            Ok(())
        } else {
            Err(Fault::Conflict)
        }
    }
    pub fn find(self, rows: &Inventory) -> Res<&Choice> {
        let mut found = None;
        for row in rows.choices() {
            if self == Self::new(&row.plan(), Some(row))? && found.replace(row).is_some() {
                return Err(Fault::Conflict);
            }
        }
        found.ok_or(Fault::Conflict)
    }
}

/// Only an explicit press in the preview can request elevation. On denial
/// return to the same preview. No automatic retries or administrative fallback.
pub fn offer(
    review: Review,
    mut button: impl FnMut(bool) -> Res<bool>,
    mut launch: impl FnMut(&str) -> Res<bool>,
) -> Res<()> {
    let mut cancelled = false;
    while button(cancelled)? {
        if launch(&review.argument())? {
            break;
        }
        cancelled = true;
    }
    Ok(())
}

/// A review argument may not become a removal, a recovery or another UAC prompt.
pub fn route(arg: Option<&[u8]>, admin: bool) -> Res<Option<Review>> {
    match arg {
        None => Ok(None),
        Some(raw) if admin => Review::parse(raw).map(Some).ok_or(Fault::Conflict),
        Some(_) => Err(Fault::Permission),
    }
}
pub fn existing(review: Option<Review>) -> Res<()> {
    if review.is_some() {
        Err(Fault::Conflict)
    } else {
        Ok(())
    }
}
