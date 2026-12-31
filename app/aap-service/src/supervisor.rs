//! Driver lifetime is always wider than the worker's I/O lifetime.
use crate::{
    contract::{Profile, Record},
    controller,
    os::{self, Handle},
    process::Worker,
    recovery::{Platform, ReturnPath},
    Result,
};
use core::num::NonZeroU64;
use traypods_aap::guard::{Lease, Outcome, Supervisor};

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Event {
    Running,
    Stop,
    Lost,
    Overdue,
    Changed,
}
pub struct Running<P: Platform> {
    pub worker: Worker,
    pub path: ReturnPath<P>,
    guard: Supervisor,
    lease: Lease,
    origin: u64,
    finished: Option<Result<()>>,
}
impl<P: Platform> Running<P> {
    pub fn open(io: P, profile: &Profile, name: &str, case: u32, stop: &Handle) -> Result<Self> {
        if io.stored()?.is_some() {
            return Err("recover before claiming");
        }
        if stop.signaled()? {
            return Err("stopped before claim");
        }
        let mut worker = Worker::launch(profile, name, case)?;
        let ticket = worker.ticket()?;
        let serial = NonZeroU64::new(u64::from_le_bytes(os::random()?)).ok_or("generation")?;
        let mut path = ReturnPath::new(
            io,
            Record {
                phase: crate::contract::Phase::Claim,
                target: profile.target.clone(),
                ticket,
                serial,
                worker: os::ProcessRef::read(&worker.process)?,
            },
        );
        let mut guard = Supervisor::default();
        let ready = (|| {
            if stop.signaled()? || worker.process.signaled()? {
                return Err("stopped before change");
            }
            // The steady-state clock is rebased only once, after bounded
            // startup (driver change, import and verification).
            let lease = path
                .start(&mut guard, 0)
                .map_err(|_| "driver not claimed")?;
            if stop.signaled()? {
                return Err("stopped while binding");
            }
            path.worker_started();
            worker.activate(&path.record.ticket)?;
            if stop.signaled()? {
                return Err("stopped before import");
            }
            let port = controller::attach(&mut path.io, &path.record)?;
            if os::wait(&[stop.0, worker.online.0, worker.process.0], 3000)? != Some(1) {
                return Err("import not acknowledged");
            }
            path.io
                .virtual_ready(&path.record, port, stop, &worker.process)?;
            if controller::lookup(&mut path.io, &path.record)? != Some(port) {
                return Err("virtual port lost during startup");
            }
            Ok(lease)
        })();
        match ready {
            Ok(lease) => Ok(Self {
                worker,
                path,
                guard,
                lease,
                origin: os::tick(),
                finished: None,
            }),
            Err(cause) => {
                worker.fence()?;
                path.worker_gone();
                match path.handback(&mut guard, 0) {
                    Ok(Outcome::Clean | Outcome::Restored) => Err(cause),
                    _ => Err("startup rollback pending"),
                }
            }
        }
    }
    pub fn watch(&mut self, stop: &Handle, maximum: u32) -> Result<Event> {
        let now = os::tick().saturating_sub(self.origin);
        let ms = (maximum as u64).min(self.lease.until.saturating_sub(now)) as u32;
        let event = os::wait(&[stop.0, self.worker.process.0, self.worker.beat.0], ms)?;
        let now = os::tick().saturating_sub(self.origin);
        match event {
            Some(0) => Ok(Event::Stop),
            Some(1) => Ok(Event::Lost),
            _ if now >= self.lease.until => Ok(Event::Overdue),
            Some(2) => {
                if self
                    .guard
                    .heartbeat(&mut self.path, &mut self.lease, now)
                    .is_err()
                {
                    Ok(Event::Changed)
                } else {
                    Ok(Event::Running)
                }
            }
            _ => Ok(Event::Running),
        }
    }
    pub fn close(&mut self) -> Result<()> {
        if let Some(done) = self.finished {
            return done;
        }
        self.worker.fence()?;
        self.path.worker_gone();
        let now = os::tick().saturating_sub(self.origin);
        let done = match self.path.handback(&mut self.guard, now) {
            Ok(Outcome::Clean | Outcome::Restored) => Ok(()),
            Ok(Outcome::ChangedByOwner) => Err("manual change detected"),
            Ok(Outcome::WaitingForDevice) => Err("adapter missing"),
            _ => Err("handback pending"),
        };
        self.finished = Some(done);
        done
    }
}
impl<P: Platform> Drop for Running<P> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
