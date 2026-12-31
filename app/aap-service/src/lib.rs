//! Narrow API shared by the standalone installer and the service.
//! Reuse the exact parser and the device eligibility check. No entry points
//! for driver changes, user sessions, dispatch, transport or worker creation.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)] // the binary uses additional methods from these modules
#[cfg(any(
    all(feature = "windows-service", feature = "bench"),
    not(any(feature = "windows-service", feature = "bench"))
))]
compile_error!("select exactly one service profile");
#[cfg(all(test, feature = "windows-service"))]
compile_error!("cannot test the hardware profile");
#[macro_use]
extern crate alloc;

pub mod preparation;
#[cfg(feature = "setup-inventory")]
pub use system::device::inventory::discover;
mod contract;
mod os;
type Result<T> = core::result::Result<T, &'static str>;

/// Parsing is side-effect free. The original bytes are the administrator's
/// local plan, never embedded in the installer or accepted through the menu.
pub struct Enrollment(contract::Profile);
impl Enrollment {
    pub fn parse(data: &[u8]) -> Result<Self> {
        contract::Profile::parse(core::str::from_utf8(data).map_err(|_| "plan encoding")?).map(Self)
    }
    pub fn usb(&self) -> (u16, u16) {
        (self.0.target.vid, self.0.target.pid)
    }
    /// For local confirmation only. Never log the USB instance or the profile.
    pub fn adapter(&self) -> (&str, &str, &str) {
        let t = &self.0.target;
        (&t.instance, &t.original.inf, &t.bridge.inf)
    }
    pub fn pairs(&self) -> usize {
        self.0.pairs.len()
    }
    pub fn sid(&self) -> &str {
        &self.0.sid
    }
    #[cfg(feature = "windows-service")]
    pub fn check_staged_pair(&self) -> Result<()> {
        system::device::preflight(&self.0.target)
    }
}

#[cfg(feature = "windows-service")]
mod controller;
#[cfg(feature = "windows-service")]
mod identity;
#[cfg(feature = "windows-service")]
mod recovery;
#[cfg(feature = "windows-service")]
mod switch;
#[cfg(feature = "windows-service")]
mod system {
    pub(crate) mod device;
    mod registry;
    mod vhci;
    // A status of SERVICE_RUNNING is sent before the service owns the radio.
    // Require the recorded live worker and the virtual PnP stack as well.
    pub(crate) fn live(plan: &[u8]) -> super::Result<bool> {
        use super::{
            contract::Record,
            controller,
            os::{Handle, ProcessRef},
            recovery::DriverState,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        };
        let store = registry::Store::open()?;
        let p = store.profile()?;
        if p.pack().as_bytes() != plan {
            return Err("profile changed");
        }
        let Some(bytes) = store.stored()? else {
            return Ok(false);
        };
        let r = Record::parse(&bytes)?;
        if (r.target.inbox() && r.phase != super::contract::Phase::Live)
            || r.target != p.target
            || device::observe(&r.target) != DriverState::Bridge
        {
            return Ok(false);
        }
        let w = Handle::take(unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                r.worker.pid,
            )
        })?;
        if ProcessRef::read(&w)? != r.worker || w.signaled()? {
            return Ok(false);
        }
        let mut controller = vhci::Controller::new();
        let Some(port) = controller::lookup(&mut controller, &r)? else {
            return Ok(false);
        };
        Ok(device::virtual_started(&r.target, port)?
            && !w.signaled()?
            && store.stored()?.as_deref() == Some(&bytes))
    }
    pub(crate) fn pending(plan: &[u8]) -> super::Result<bool> {
        let store = registry::Store::open()?;
        let p = store.profile()?;
        if p.pack().as_bytes() != plan {
            return Err("profile replaced");
        }
        // A missing record alone is insufficient. Verify the physical
        // adapter, parent, container, driver, class and started state.
        Ok(store.stored()?.is_some()
            || device::observe(&p.target) != super::recovery::DriverState::Original
            || store.stored()?.is_some())
    }
}
/// Called only when the service is fully stopped. Re-check canonical
/// profile bytes, protection, reboot barrier and pending recovery.
#[cfg(feature = "windows-service")]
pub fn pending_return(plan: &[u8]) -> Result<bool> {
    system::pending(plan)
}

#[cfg(feature = "windows-service")]
pub fn online(plan: &[u8]) -> Result<bool> {
    system::live(plan)
}

/// Read local stereo ancestry using the caller identity. Do not serialize it to disk.
#[cfg(feature = "setup-inventory")]
pub fn local_inventory() -> Result<preparation::Inventory> {
    discover(&os::actor(os::pid())?)
}
