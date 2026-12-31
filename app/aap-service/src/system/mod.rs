//! Only linked in the windows-service profile. There is no interactive
//! radio path, installer or provisioner in the host.
mod device;
mod registry;
mod scm;
mod vhci;

use crate::{
    contract::{Record, Target},
    controller::{Io, Op},
    recovery::{DriverState, Platform},
    Result,
};
use alloc::vec::Vec;
pub use device::open_radio;
pub use scm::{dispatch, verify_supervisor};
pub use vhci::kernel_peer;

struct Native {
    store: registry::Store,
    control: vhci::Controller,
}
impl Native {
    fn open() -> Result<Self> {
        Ok(Self {
            store: registry::Store::open()?,
            control: vhci::Controller::new(),
        })
    }
}
impl Io for Native {
    fn settle(&mut self, t: &crate::contract::Ticket) {
        self.control.settle(t)
    }
    fn submit(&mut self, op: Op, input: &[u8], max: usize) -> Result<Vec<u8>> {
        self.control.submit(op, input, max)
    }
}
impl Platform for Native {
    fn stored(&self) -> Result<Option<Vec<u8>>> {
        self.store.stored()
    }
    fn replace(&mut self, was: Option<&[u8]>, next: Option<&[u8]>) -> Result<()> {
        self.store.replace(was, next)
    }
    fn observe(&self, t: &Target) -> DriverState {
        device::observe(t)
    }
    fn confirm_exit(&self, r: &Record) -> Result<()> {
        r.worker.wait_for_exit()
    }
    fn virtual_ready(
        &mut self,
        r: &Record,
        port: u32,
        stop: &crate::os::Handle,
        worker: &crate::os::Handle,
    ) -> Result<()> {
        device::verify_virtual(&r.target, port, stop, worker)
    }
    fn preflight(&mut self, t: &Target) -> Result<()> {
        scm::can_claim()?;
        device::preflight(t)
    }
    fn select(&mut self, r: &Record, from: DriverState) -> Result<()> {
        let changed = device::select(&r.target, from, || {
            if from == DriverState::Original {
                scm::can_claim()?;
                if self.store.profile()?.target != r.target {
                    return Err("plan replaced");
                }
            }
            if self.stored()?.as_deref() != Some(&r.pack()) {
                return Err("binding no longer owned");
            }
            Ok(())
        });
        if changed == Err(registry::WAIT) {
            self.store.defer_until_restart()?;
        }
        changed
    }
}
