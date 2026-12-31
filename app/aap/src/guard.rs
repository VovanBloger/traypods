//! Radio handback policy for a supervisor independent of the data pump.
//! No Windows driver management here. The bench implements Host in memory.
//! A future privileged host MUST persist its exact restore record before claim,
//! attest the instance on each operation and provide exclusive serialization.
use crate::{proxy::UsbHciTransport, session::Session};
use core::num::NonZeroU64;

pub const GRACE_MS: u64 = 3000;
const RETRY_MS: u64 = 1000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Instance {
    // Stable host inventory keys, not USB port indices or a first matching VID.
    pub device: NonZeroU64,
    pub original_driver: NonZeroU64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Lease {
    pub target: Instance,
    pub generation: NonZeroU64,
    pub until: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Binding {
    Original,
    Owned(NonZeroU64),
    Missing,
    Other,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault {
    Busy,
    WrongAdapter,
    Journal,
    Claim,
    Verify,
    Stale,
    Expired,
    Drain,
    Retry,
    Conflict,
}
pub type GuardResult<T> = core::result::Result<T, Fault>;

/// These methods are on the supervisor side, not available to the UI.
/// Every mutating operation must compare the complete lease at commit time.
pub trait Host {
    fn record(&self) -> GuardResult<Option<Lease>>;
    fn binding(&self, expected: Instance) -> Binding;
    fn arm(&mut self, lease: Lease) -> GuardResult<()>;
    fn renew(&mut self, expected: Lease, next: Lease) -> GuardResult<()>;
    fn claim(&mut self, expected: Lease) -> GuardResult<()>;
    /// Stop the owning worker and drain its I/O before restoring the binding.
    fn restore(&mut self, expected: Lease) -> GuardResult<()>;
    fn disarm(&mut self, expected: Lease) -> GuardResult<()>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stop {
    Close,
    Suspend,
    Lost,
    WorkerFailure,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Clean,
    Watching,
    Restored,
    WaitingForDevice,
    ChangedByOwner,
}
#[derive(Default)]
pub struct Supervisor {
    retry: Option<(Lease, u64)>,
    last: Option<u64>,
}
impl Supervisor {
    /// The owner must supply a new non-reused generation and a verified
    /// target. There is deliberately no "find the first radio" path.
    pub fn start(
        &mut self,
        h: &mut impl Host,
        target: Instance,
        generation: NonZeroU64,
        now: u64,
    ) -> GuardResult<Lease> {
        if self.last.is_some_and(|last| last >= generation.get()) {
            return Err(Fault::Stale);
        }
        if h.record()?.is_some() {
            return Err(Fault::Busy);
        }
        if h.binding(target) != Binding::Original {
            return Err(Fault::WrongAdapter);
        }
        let lease = Lease {
            target,
            generation,
            until: now.checked_add(GRACE_MS).ok_or(Fault::Expired)?,
        };
        h.arm(lease)?;
        self.last = Some(generation.get());
        if h.record()? != Some(lease) {
            return Err(Fault::Journal);
        }
        let claim = h.claim(lease).and_then(|()| {
            if h.binding(target) == Binding::Owned(generation) {
                Ok(())
            } else {
                Err(Fault::Verify)
            }
        });
        if let Err(reason) = claim {
            self.recover(h, lease)?;
            return Err(reason);
        }
        self.retry = None;
        Ok(lease)
    }
    pub fn heartbeat(&mut self, h: &mut impl Host, lease: &mut Lease, now: u64) -> GuardResult<()> {
        if h.record()? != Some(*lease) {
            return Err(Fault::Stale);
        }
        let until = now.checked_add(GRACE_MS).ok_or(Fault::Expired)?;
        if now >= lease.until || until < lease.until {
            self.recover(h, *lease)?;
            return Err(Fault::Expired);
        }
        if h.binding(lease.target) != Binding::Owned(lease.generation) {
            self.recover(h, *lease)?;
            return Err(Fault::Verify);
        }
        let next = Lease { until, ..*lease };
        if h.renew(*lease, next).is_err() {
            self.recover(h, *lease)?;
            return Err(Fault::Journal);
        }
        *lease = next;
        Ok(())
    }
    /// Evaluate periodically in the supervisor. Use boot=true *only* after
    /// acquiring the exclusive supervisor lock and finding a recovery record.
    pub fn check(&mut self, h: &mut impl Host, now: u64, boot: bool) -> GuardResult<Outcome> {
        let Some(lease) = h.record()? else {
            self.retry = None;
            return Ok(Outcome::Clean);
        };
        self.last = Some(self.last.unwrap_or(0).max(lease.generation.get()));
        if let Some((previous, when)) = self.retry {
            // A new worker or renewed lease invalidates the old retry intent.
            if previous != lease {
                self.retry = None;
            } else if now < when {
                return Err(Fault::Retry);
            }
        }
        if !boot
            && now < lease.until
            && self.retry.is_none()
            && h.binding(lease.target) == Binding::Owned(lease.generation)
        {
            return Ok(Outcome::Watching);
        }
        let result = self.recover(h, lease);
        if !matches!(result, Ok(Outcome::Restored)) {
            self.retry = Some((lease, now.saturating_add(RETRY_MS)));
        }
        result
    }
    pub fn stop<T: UsbHciTransport>(
        &mut self,
        h: &mut impl Host,
        lease: Lease,
        s: &mut Session<T>,
        _reason: Stop,
    ) -> GuardResult<Outcome> {
        // Never skip handback if draining a detached device fails.
        let drained = s.close();
        let result = self.recover(h, lease)?;
        if drained.is_err() && result == Outcome::Restored {
            return Err(Fault::Drain);
        }
        Ok(result)
    }
    fn recover(&mut self, h: &mut impl Host, lease: Lease) -> GuardResult<Outcome> {
        if h.record()? != Some(lease) {
            return Err(Fault::Stale);
        }
        match h.binding(lease.target) {
            Binding::Original => {}
            Binding::Owned(token) if token == lease.generation => h.restore(lease)?,
            Binding::Missing => return Ok(Outcome::WaitingForDevice),
            _ => return Ok(Outcome::ChangedByOwner),
        }
        if h.binding(lease.target) != Binding::Original {
            return Err(Fault::Verify);
        }
        h.disarm(lease)?;
        if h.record()?.is_some() {
            return Err(Fault::Journal);
        }
        self.retry = None;
        Ok(Outcome::Restored)
    }
}
#[cfg(test)]
mod tests;
