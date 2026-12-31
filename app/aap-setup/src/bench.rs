//! Inert stand. No hardware handles, SCM APIs or driver-store operations.
//! Persistent state is represented as bytes, never as a trusted Rust value.
use crate::{
    engine::{self, Fault, Machine, Outcome, Res},
    pack::{Package, HOST, PARTS},
    receipt::{Receipt, Step, STEPS},
};
use core::num::NonZeroU128;
use traypods_aap_service::Enrollment;
// Exercise the same inbox binding profile through install, rollback and
// interrupted recovery. All device IDs and driver versions are synthetic.
pub const PLAN: &[u8] = concat!(
    "TP-AAP-1\ninstance=USB\\VID_1234&PID_7001\\LABONLY\n",
    "container=00000000000000000000000000000001\nparent=USB\\ROOT_HUB30\\LAB\n",
    "interface=a5dcbf10653011d2901f00c04fb951ed\n",
    "original=bth.inf|BTHUSB|bthusb|000a000000010001\n",
    "bridge=winusb.inf|WINUSB|winusb|000a000065000001\n",
    "sid=S-1-5-21-10-20-30-1001\nheadset=020000000001/200a\n"
)
.as_bytes();
#[derive(Default, Clone)]
pub struct Sim {
    raw: Option<[u8; crate::receipt::LEN]>,
    state: [u128; 7],
    fail: Option<(Step, bool)>,
    block: Option<Step>,
    recovery: bool,
    conflict: bool,
    change_count: u32,
    moves: u32,
    fail_save: u32,
    fail_saved: bool,
    deferred: Option<Step>,
    pub evidence: u32,
}
pub const ID: NonZeroU128 = NonZeroU128::new(71).unwrap();
fn ordinal(step: Step) -> usize {
    STEPS.iter().position(|v| *v == step).unwrap()
}
fn mock_name(driver: usize) -> u32 {
    [0, 431][driver]
}
impl Sim {
    fn clean(&self) -> bool {
        self.raw.is_none() && self.state == [0; 7]
    }
    pub fn add(&mut self, p: &Package) -> Res<Outcome> {
        engine::install(self, p, PLAN, ID)
    }
    pub fn take(&mut self) -> Res<Outcome> {
        engine::remove(self)
    }
}
impl Machine for Sim {
    fn read(&self) -> Res<Option<Receipt>> {
        self.raw
            .as_ref()
            .map(|b| Receipt::decode(b).ok_or(Fault::Journal))
            .transpose()
    }
    fn write(&mut self, old: Option<Receipt>, new: Option<Receipt>) -> Res<()> {
        if old != self.read()? {
            return Err(Fault::Journal);
        }
        self.moves += 1;
        let fail = self.moves == self.fail_save;
        if fail && !self.fail_saved {
            return Err(Fault::Journal);
        }
        self.raw = new.map(|x| x.encode().ok_or(Fault::Journal)).transpose()?;
        if fail {
            return Err(Fault::Journal);
        }
        Ok(())
    }
    fn preflight(&self, e: &Enrollment) -> Res<()> {
        if self.conflict || !self.clean() {
            return Err(Fault::Conflict);
        }
        if e.usb() != (0x1234, 0x7001) || e.pairs() != 1 {
            return Err(Fault::Unsupported);
        }
        Ok(())
    }
    #[cfg(test)]
    fn accept_root(&self, r: &Receipt, _: &Enrollment) -> Res<()> {
        if self.conflict || self.state[..4] != [r.id.get(); 4] || self.state[4..] != [0; 3] {
            return Err(Fault::Device);
        }
        Ok(())
    }
    fn apply(
        &mut self,
        r: &Receipt,
        step: Step,
        p: Option<&Package>,
        plan: &[u8],
    ) -> Res<Option<u32>> {
        let n = ordinal(step);
        if self.read()? != Some(*r)
            || !r.incomplete
            || r.count as usize != n + 1
            || self.state[n] != 0
            || self.state[..n].iter().any(|v| *v != r.id.get())
        {
            return Err(Fault::Conflict);
        }
        if self.fail == Some((step, false)) {
            return Err(Fault::Permission);
        }
        if step == Step::Settings && crate::digest::sha(plan) != Some(r.plan) {
            return Err(Fault::Plan);
        }
        if p.is_some() != (step == Step::Files) {
            return Err(Fault::Trust);
        }
        if let Some(p) = p {
            for (i, part) in PARTS.iter().enumerate() {
                if crate::digest::sha(p.at(i)) != Some(part.hash) || part.name.is_empty() {
                    return Err(Fault::Trust);
                }
            }
            if p.at(HOST).is_empty() {
                return Err(Fault::Files);
            }
        }
        self.state[n] = r.id.get();
        self.change_count += 1;
        if self.deferred == Some(step) {
            return Err(Fault::Reboot);
        }
        if self.fail == Some((step, true)) {
            return Err(match step {
                Step::Files => Fault::Trust,
                Step::Filter | Step::Controller => Fault::Driver,
                Step::Root => Fault::Device,
                Step::Start => Fault::Start,
                _ => Fault::Service,
            });
        }
        Ok(step.driver().map(mock_name))
    }
    fn undo(&mut self, r: &Receipt, step: Step) -> Res<()> {
        let n = ordinal(step);
        if self.state[n + 1..].iter().any(|v| *v != 0) {
            return Err(Fault::Journal);
        }
        if self.recovery {
            return Err(Fault::ReturnPending);
        }
        if self.block == Some(step) {
            return Err(Fault::Busy);
        }
        if self.state[n] != 0 {
            if self.state[n] != r.id.get() {
                return Err(Fault::Conflict);
            }
            if let Some(idx) = step.driver() {
                if r.published[idx] != Some(mock_name(idx)) {
                    return Err(Fault::UnknownOwner);
                }
            }
            self.state[n] = 0;
            self.change_count += 1;
            self.evidence |= 1 << n;
        }
        Ok(())
    }
    fn healthy(&self, r: &Receipt) -> Res<()> {
        if self.state != [r.id.get(); 7] || self.recovery {
            return Err(Fault::Start);
        }
        Ok(())
    }
}
fn prove(condition: bool) -> Res<()> {
    if condition {
        Ok(())
    } else {
        Err(Fault::Journal)
    }
}
pub fn matrix(p: &Package) -> Res<(u32, u32, u32)> {
    preparation::exercise()?;
    let mut db = Sim::default();
    prove(db.add(p)? == Outcome::Installed)?;
    prove(db.add(p)? == Outcome::Unchanged && db.change_count == 7)?;
    db.recovery = true;
    prove(db.take()? == Outcome::Pending(Fault::ReturnPending) && db.state == [71; 7])?;
    db.recovery = false;
    prove(db.take()? == Outcome::Recovered && db.clean() && db.evidence == 127)?;
    prove(db.take()? == Outcome::Absent)?;
    let mut result = (0, 0, 0);
    for step in STEPS {
        for after in [false, true] {
            let mut db = Sim {
                fail: Some((step, after)),
                ..Sim::default()
            };
            let report = db.add(p)?;
            if step.driver().is_some() && after {
                // Deliberate power-loss window between SetupCopyOEMInf and
                // the receipt. Refuse to remove a package without proof.
                prove(report == Outcome::Pending(Fault::UnknownOwner) && db.raw.is_some())?;
                prove(db.take()? == report && db.state[ordinal(step)] == 71)?;
                result.1 += 1;
            } else {
                prove(matches!(report, Outcome::RolledBack(_)) && db.clean())?;
                result.0 += 1;
            }
        }
        let mut db = Sim {
            block: Some(step),
            ..Sim::default()
        };
        prove(db.add(p)? == Outcome::Installed)?;
        prove(db.take()? == Outcome::Pending(Fault::Busy))?;
        db.block = None;
        prove(db.take()? == Outcome::Recovered && db.clean())?;
        result.2 += 1;
    }
    let mut taken = Sim {
        conflict: true,
        ..Sim::default()
    };
    prove(taken.add(p) == Err(Fault::Conflict) && taken.change_count == 0)?;
    Ok(result)
}

mod preparation;
#[cfg(test)]
mod tests;
