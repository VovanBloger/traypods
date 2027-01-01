//! Exactly one privileged writer. Both the synthetic and native backends
//! follow this journal. Never replay a forward step on ambiguous state.
use crate::{
    digest::sha,
    pack::Package,
    receipt::{Phase, Receipt, Step, STEPS},
};
use core::{borrow::Borrow, num::NonZeroU128};
use traypods_aap_service::Enrollment;
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Fault {
    #[cfg(feature = "windows-setup")]
    Elevation,
    #[cfg(feature = "windows-setup")]
    Inventory,
    #[cfg(feature = "windows-setup")]
    NoPair,
    #[cfg(feature = "windows-setup")]
    ExternalUsbip,
    #[cfg(feature = "windows-setup")]
    ExistingInstall,
    Plan,
    Conflict,
    Journal,
    Reboot,
    ReturnPending,
    Trust,
    Files,
    Driver,
    Device,
    Service,
    Start,
    Busy,
    UnknownOwner,
    Unsupported,
    Permission,
}
pub type Res<T> = Result<T, Fault>;
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Outcome {
    Installed,
    Unchanged,
    Removed,
    Recovered,
    Absent,
    RolledBack(Fault),
    /// No new claim until a later, explicit recovery completes.
    Pending(Fault),
}
/// No backend may infer ownership from a prefix, display name, PID or VID.
pub trait Machine {
    fn read(&self) -> Res<Option<Receipt>>;
    fn write(&mut self, old: Option<Receipt>, new: Option<Receipt>) -> Res<()>;
    fn shared(&self) -> Option<crate::receipt::Shared> {
        None
    }
    fn preflight(&self, enrollment: &Enrollment) -> Res<()>;
    fn bindings(&self, _r: &Receipt) -> Res<[[u8; 32]; 2]> {
        Ok([[0; 32]; 2])
    }
    #[cfg(any(test, feature = "windows-setup"))]
    fn accept_root(&self, _r: &Receipt, _enrollment: &Enrollment) -> Res<()> {
        Err(Fault::Conflict)
    }
    fn apply(
        &mut self,
        r: &Receipt,
        step: Step,
        package: Option<&Package>,
        plan: &[u8],
    ) -> Res<Option<u32>>;
    /// Must be idempotent, including after completing the operation but
    /// losing the process before updating the receipt.
    fn undo(&mut self, r: &Receipt, step: Step) -> Res<()>;
    fn healthy(&self, r: &Receipt) -> Res<()>;
}

fn saved(io: &mut impl Machine, old: Option<Receipt>, new: Option<Receipt>) -> Res<()> {
    if io.read()? != old || new.is_some_and(|r| r.encode().is_none()) {
        return Err(Fault::Journal);
    }
    io.write(old, new)?;
    if io.read()? != new {
        return Err(Fault::Journal);
    }
    Ok(())
}
fn install_steps(
    io: &mut impl Machine,
    r: Receipt,
    p: impl Borrow<Package>,
    plan: &[u8],
) -> Res<()> {
    let payload = Some(p);
    saved(io, None, Some(r))?;
    forward(io, r, payload, plan)
}
fn forward(
    io: &mut impl Machine,
    mut r: Receipt,
    mut payload: Option<impl Borrow<Package>>,
    plan: &[u8],
) -> Res<()> {
    for step in STEPS.into_iter().skip(r.count as usize) {
        let intent = Receipt {
            count: r.count + 1,
            incomplete: true,
            ..r
        };
        saved(io, Some(r), Some(intent))?;
        // Only the file stage needs the uncompressed payload. Drop it
        // before driver publication, service startup and any recovery.
        let assigned = io.apply(&intent, step, payload.as_ref().map(Borrow::borrow), plan)?;
        drop(payload.take());
        r = Receipt {
            incomplete: false,
            ..intent
        };
        if let Some(n) = step.driver() {
            r.published[n] = Some(assigned.ok_or(Fault::UnknownOwner)?);
        } else if assigned.is_some() {
            return Err(Fault::UnknownOwner);
        }
        if step == Step::Root {
            r.bindings = io.bindings(&r)?;
        }
        saved(io, Some(intent), Some(r))?;
    }
    io.healthy(&r)?;
    saved(
        io,
        Some(r),
        Some(Receipt {
            phase: Phase::Ready,
            ..r
        }),
    )
}
fn back(io: &mut impl Machine, mut r: Receipt) -> Res<()> {
    if r.phase != Phase::Returning {
        let next = Receipt {
            phase: Phase::Returning,
            ..r
        };
        saved(io, Some(r), Some(next))?;
        r = next;
    }
    while r.count > 0 {
        if io.read()? != Some(r) {
            return Err(Fault::Journal);
        }
        let step = STEPS[r.count as usize - 1];
        io.undo(&r, step)?;
        let mut next = Receipt {
            incomplete: false,
            count: r.count - 1,
            ..r
        };
        if let Some(i) = step.driver() {
            next.published[i] = None;
        }
        saved(io, Some(r), Some(next))?;
        r = next;
    }
    saved(io, Some(r), None)
}
pub fn enroll(plan: &[u8]) -> Res<Enrollment> {
    if plan.len() > 4096 {
        return Err(Fault::Plan);
    }
    Enrollment::parse(plan).map_err(|_| Fault::Plan)
}
/// Authorization is still required after this read-only compatibility check.
/// A preview cannot be used to bypass the fresh checks in install().
pub fn preview(io: &impl Machine, plan: &[u8]) -> Res<alloc::string::String> {
    if io.read()?.is_some() {
        return Err(Fault::Journal);
    }
    let e = enroll(plan)?;
    io.preflight(&e)?;
    let (instance, original, bridge) = e.adapter();
    let pairs = tr!(PairCount, e.pairs());
    Ok(format!("{instance}\n{original} → {bridge}   ·   {pairs}"))
}

#[cfg(any(test, feature = "windows-setup"))]
pub fn confirmed(
    io: &mut impl Machine,
    data: &[u8],
    current: &[u8],
    id: NonZeroU128,
) -> Res<Outcome> {
    if data != current || io.read()?.is_some() {
        return Err(Fault::Conflict);
    }
    let package = Package::decode(crate::pack::PACKED).ok_or(Fault::Trust)?;
    install(io, package, data, id)
}

pub fn install(
    io: &mut impl Machine,
    p: impl Borrow<Package>,
    plan: &[u8],
    id: NonZeroU128,
) -> Res<Outcome> {
    let e = enroll(plan)?;
    let hash = sha(plan).ok_or(Fault::Plan)?;
    if let Some(old) = io.read()? {
        if old.phase != Phase::Ready {
            return Ok(Outcome::Pending(Fault::Journal));
        }
        if old.plan != hash {
            return Err(Fault::Conflict);
        }
        io.healthy(&old)?;
        return Ok(Outcome::Unchanged);
    }
    io.preflight(&e)?;
    let request = Receipt {
        shared: io.shared(),
        ..Receipt::begin(id, hash)
    };
    let result = install_steps(io, request, p, plan);
    finish(io, request, result)
}

// A driver rebind may return REBOOT. Only verify the existing root, never replay
// the interrupted operation. Any other interruption is recovery-only.
#[cfg(any(test, feature = "windows-setup"))]
pub fn resume(io: &mut impl Machine, paused: Receipt, plan: &[u8]) -> Res<Outcome> {
    if paused.phase != Phase::AwaitingUsb
        || io.read()? != Some(paused)
        || sha(plan) != Some(paused.plan)
    {
        return Err(Fault::Conflict);
    }
    io.accept_root(&paused, &enroll(plan)?)?;
    let r = Receipt {
        phase: Phase::Building,
        incomplete: false,
        bindings: io.bindings(&paused)?,
        ..paused
    };
    saved(io, Some(paused), Some(r))?;
    let result = forward(io, r, None::<&Package>, plan);
    finish(io, r, result)
}

fn finish(io: &mut impl Machine, request: Receipt, result: Res<()>) -> Res<Outcome> {
    let id = request.id;
    let hash = request.plan;
    match result {
        Ok(()) => Ok(Outcome::Installed),
        Err(cause) => {
            let current = match io.read() {
                Ok(Some(r)) if r.id == id && r.plan == hash => r,
                Ok(None) => return Err(cause),
                _ => return Ok(Outcome::Pending(Fault::Journal)),
            };
            if cause == Fault::Reboot {
                if current.phase == Phase::Building
                    && current.count == 4
                    && current.incomplete
                    && current.shared.is_none_or(|x| x.upgrade)
                {
                    saved(
                        io,
                        Some(current),
                        Some(Receipt {
                            phase: Phase::AwaitingUsb,
                            ..current
                        }),
                    )?;
                }
                return Ok(Outcome::Pending(cause));
            }
            match back(io, current) {
                Ok(()) => Ok(Outcome::RolledBack(cause)),
                Err(e) => Ok(Outcome::Pending(e)),
            }
        }
    }
}
pub fn remove(io: &mut impl Machine) -> Res<Outcome> {
    let Some(r) = io.read()? else {
        return Ok(Outcome::Absent);
    };
    match back(io, r) {
        Ok(()) => Ok(if r.phase == Phase::Ready {
            Outcome::Removed
        } else {
            Outcome::Recovered
        }),
        Err(e) => Ok(Outcome::Pending(e)),
    }
}
