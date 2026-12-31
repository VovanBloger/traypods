//! One supervisor owns the journal and the driver. The pump is never given the
//! journal key. Do not depend on any process-local deadline after a restart.
use crate::{
    contract::{Phase, Record, Target},
    controller::{self, Io},
    Result,
};
use alloc::vec::Vec;
use core::num::NonZeroU64;
use traypods_aap::guard::{
    Binding, Fault, GuardResult, Host, Instance, Lease, Outcome, Supervisor,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DriverState {
    Original,
    Bridge,
    // Exact but stopped bridge, or a class transition without a live
    // driver. Never grant the worker access to any of these states.
    StoppedBridge,
    UsbClassOnly,
    BluetoothClassOnly,
    Absent,
    Foreign,
    Transition,
}

/// Implementations re-open just the recorded instance and re-attest the
/// container, physical parent, driver identity and expected state at commit.
pub trait Platform: Io {
    fn stored(&self) -> Result<Option<Vec<u8>>>;
    fn replace(&mut self, expected: Option<&[u8]>, value: Option<&[u8]>) -> Result<()>;
    fn observe(&self, t: &Target) -> DriverState;
    fn preflight(&mut self, t: &Target) -> Result<()>;
    fn virtual_ready(
        &mut self,
        r: &Record,
        port: u32,
        stop: &crate::os::Handle,
        worker: &crate::os::Handle,
    ) -> Result<()>;
    fn select(&mut self, record: &Record, from: DriverState) -> Result<()>;
    fn confirm_exit(&self, record: &Record) -> Result<()>;
}
pub struct ReturnPath<P: Platform> {
    pub io: P,
    pub record: Record,
    active: Option<Lease>,
    // Can only be set after a worker is absent, waiting at the pre-claim
    // gate, or its process handle is signalled. Never restore over live I/O.
    fenced: bool,
    released: bool,
}
impl<P: Platform> ReturnPath<P> {
    pub fn new(io: P, record: Record) -> Self {
        Self {
            io,
            record,
            active: None,
            fenced: true,
            released: false,
        }
    }
    fn ticket(&self) -> Instance {
        // This opaque ticket is local to the current record. Every mutation
        // below compares the entire persisted record, not just this number.
        Instance {
            device: self.record.serial,
            original_driver: NonZeroU64::new(self.record.target.original.version).unwrap(),
        }
    }
    pub fn start(&mut self, s: &mut Supervisor, now: u64) -> GuardResult<Lease> {
        if self.io.stored().map_err(|_| Fault::Journal)?.is_some() {
            return Err(Fault::Busy);
        }
        self.io
            .preflight(&self.record.target)
            .map_err(|_| Fault::WrongAdapter)?;
        if controller::lookup(&mut self.io, &self.record)
            .map_err(|_| Fault::Verify)?
            .is_some()
        {
            return Err(Fault::Busy);
        }
        s.start(self, self.ticket(), self.record.serial, now)
    }
    pub fn worker_started(&mut self) {
        self.fenced = false
    }
    pub fn worker_gone(&mut self) {
        self.fenced = true
    }
    pub fn handback(&mut self, s: &mut Supervisor, now: u64) -> GuardResult<Outcome> {
        if !self.fenced {
            return Err(Fault::Busy);
        }
        if self.record()?.is_none() {
            return Ok(Outcome::Clean);
        }
        // Attempt to stop our own virtual endpoint even if the physical
        // device was unplugged. A VHCI failure cannot suppress PnP recovery.
        self.released = controller::disconnect(&mut self.io, &self.record).is_ok();
        s.check(self, now, true)
    }
    fn require(&self, l: Lease) -> GuardResult<()> {
        if self.record()? != Some(l) {
            return Err(Fault::Stale);
        }
        Ok(())
    }
    fn advance(&mut self, phase: Phase) -> GuardResult<()> {
        if !self.record.target.inbox() || self.record.phase == phase {
            return Ok(());
        }
        if !self.fenced {
            return Err(Fault::Busy);
        }
        let next = self.record.successor(phase).map_err(|_| Fault::Journal)?;
        self.io
            .replace(Some(&self.record.pack()), Some(&next.pack()))
            .map_err(|_| Fault::Journal)?;
        self.record = next;
        self.verify_bytes()?.then_some(()).ok_or(Fault::Journal)
    }
    fn recoverable(&self, state: DriverState) -> bool {
        if !self.fenced {
            return false;
        }
        match state {
            DriverState::Bridge | DriverState::StoppedBridge => true,
            DriverState::UsbClassOnly => {
                self.record.target.inbox() && self.record.phase != Phase::Live
            }
            DriverState::BluetoothClassOnly => {
                self.record.target.inbox() && self.record.phase == Phase::Return
            }
            _ => false,
        }
    }
    fn verify_bytes(&self) -> GuardResult<bool> {
        let Some(raw) = self.io.stored().map_err(|_| Fault::Journal)? else {
            return if self.active.is_some() {
                Err(Fault::Journal)
            } else {
                Ok(false)
            };
        };
        if raw != self.record.pack() {
            return Err(Fault::Conflict);
        }
        Ok(true)
    }
}
impl<P: Platform> Host for ReturnPath<P> {
    fn record(&self) -> GuardResult<Option<Lease>> {
        if !self.verify_bytes()? {
            return Ok(None);
        }
        Ok(Some(self.active.unwrap_or_else(|| Lease {
            target: self.ticket(),
            generation: self.record.serial,
            until: 0,
        })))
    }
    fn binding(&self, t: Instance) -> Binding {
        if t != self.ticket() {
            return Binding::Other;
        }
        match self.io.observe(&self.record.target) {
            DriverState::Original => Binding::Original,
            DriverState::Bridge => Binding::Owned(self.record.serial),
            state if self.recoverable(state) => Binding::Owned(self.record.serial),
            DriverState::UsbClassOnly
            | DriverState::BluetoothClassOnly
            | DriverState::StoppedBridge => Binding::Other,
            DriverState::Transition | DriverState::Absent => Binding::Missing,
            DriverState::Foreign => Binding::Other,
        }
    }
    fn arm(&mut self, l: Lease) -> GuardResult<()> {
        if l.target != self.ticket()
            || l.generation != self.record.serial
            || !self.fenced
            || self.active.is_some()
        {
            return Err(Fault::Conflict);
        }
        let data = self.record.pack();
        if Record::parse(&data).ok().as_ref() != Some(&self.record) {
            return Err(Fault::Journal);
        }
        self.io
            .replace(None, Some(&data))
            .map_err(|_| Fault::Journal)?;
        self.active = Some(l);
        self.require(l)
    }
    fn renew(&mut self, old: Lease, next: Lease) -> GuardResult<()> {
        self.require(old)?;
        if old.target != next.target || old.generation != next.generation || next.until < old.until
        {
            return Err(Fault::Stale);
        }
        self.active = Some(next);
        Ok(())
    }
    fn claim(&mut self, l: Lease) -> GuardResult<()> {
        self.require(l)?;
        if !self.fenced || self.binding(l.target) != Binding::Original {
            return Err(Fault::Conflict);
        }
        self.io
            .select(&self.record, DriverState::Original)
            .map_err(|_| Fault::Claim)?;
        if self.io.observe(&self.record.target) != DriverState::Bridge {
            return Err(Fault::Verify);
        }
        self.advance(Phase::Live)
    }
    fn restore(&mut self, l: Lease) -> GuardResult<()> {
        self.require(l)?;
        if !self.fenced {
            return Err(Fault::Busy);
        }
        let from = self.io.observe(&self.record.target);
        if !self.recoverable(from) {
            return Err(Fault::Conflict);
        }
        self.advance(Phase::Return)?;
        self.io
            .select(&self.record, from)
            .map_err(|_| Fault::Verify)
    }
    fn disarm(&mut self, l: Lease) -> GuardResult<()> {
        self.require(l)?;
        if !self.fenced || self.binding(l.target) != Binding::Original {
            return Err(Fault::Verify);
        }
        if !self.released {
            controller::disconnect(&mut self.io, &self.record).map_err(|_| Fault::Drain)?;
            self.released = true;
        }
        if self.binding(l.target) != Binding::Original {
            return Err(Fault::Conflict);
        }
        self.io
            .replace(Some(&self.record.pack()), None)
            .map_err(|_| Fault::Journal)?;
        self.active = None;
        if self.io.stored().map_err(|_| Fault::Journal)?.is_some() {
            return Err(Fault::Journal);
        }
        Ok(())
    }
}
/// Startup recovery precedes provisioning. It cannot start a new claim.
pub fn replay<P: Platform>(mut io: P) -> Result<P> {
    if let Some(data) = io.stored()? {
        let record = Record::parse(&data)?;
        io.confirm_exit(&record)?;
        let mut old = ReturnPath::new(io, record);
        match old.handback(&mut Supervisor::default(), 0) {
            Ok(Outcome::Restored | Outcome::Clean) => io = old.io,
            Ok(Outcome::ChangedByOwner) => return Err("driver changed by owner"),
            Ok(Outcome::WaitingForDevice) => return Err("waiting for recorded USB instance"),
            _ => return Err("return pending"),
        }
    }
    Ok(io)
}
