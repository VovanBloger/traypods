//! The same service lifecycle runs on SCM and on the synthetic host.
//! The platform supplies resources and control notifications, not policy.
use crate::{
    contract::{Profile, Record},
    lifecycle::{Intent, State},
    os::{self, Handle},
    recovery::{self, DriverState, Platform},
    supervisor::{Event, Running},
    Result,
};

pub trait Environment {
    type Backend: Platform;
    fn open(&self) -> Result<Self::Backend>;
    fn plan(&self, io: &Self::Backend) -> Result<Profile>;
    fn serving(&self) -> Result<()>;
    fn stopping(&self);
    fn wait(&self, signal: &Handle, ms: u32) -> Result<()> {
        os::wait(&[signal.0], ms).map(|_| ())
    }
    fn watch(&self, run: &mut Running<Self::Backend>, signal: &Handle) -> Result<Event> {
        run.watch(signal, 3000)
    }
}
/// Startup with a journal is recovery-only. It is independent of Plan,
/// eligibility for a new session, menu availability and current user.
fn restore(env: &impl Environment, intent: &Intent, signal: &Handle) -> Result<()> {
    let mut delay = 1000;
    let mut attempts = 0;
    loop {
        let io = env.open()?;
        let Some(bytes) = io.stored()? else {
            return Ok(());
        };
        let record = Record::parse(&bytes)?;
        let state = io.observe(&record.target);
        if recovery::replay(io).is_ok() {
            return Ok(());
        }
        match state {
            DriverState::Foreign => return Err("manual binding retained"),
            // Only a physically absent adapter warrants indefinite waiting.
            // Preserve the record and report a stuck or disabled device.
            DriverState::Absent => {}
            _ => {
                attempts += 1;
                if attempts >= 3 {
                    return Err("recovery pending");
                }
            }
        }
        signal.reset()?;
        if intent.state() == State::Exit {
            return Err("recovery pending at shutdown");
        }
        env.wait(signal, delay)?;
        delay = (delay * 2).min(60000);
    }
}
pub fn serve(env: &impl Environment, intent: &Intent, signal: &Handle, menu: &str) -> Result<()> {
    let initial = env.open()?;
    let pending = initial.stored()?.is_some();
    if !pending {
        env.plan(&initial)?;
    }
    drop(initial);
    env.serving()?;
    if pending {
        return restore(env, intent, signal);
    }
    loop {
        signal.reset()?;
        let phase = intent.state();
        match phase {
            State::Exit => return Ok(()),
            State::Asleep => {
                env.wait(signal, u32::MAX)?;
                continue;
            }
            State::Ready(_) => {}
        }
        let io = env.open()?;
        let profile = env.plan(&io)?;
        let result = (|| {
            let mut run = Running::open(io, &profile, menu, 0, signal)?;
            let reason = loop {
                match env.watch(&mut run, signal) {
                    Ok(Event::Running) => continue,
                    Ok(Event::Stop) => break Ok(()),
                    _ => break Err("worker stopped unexpectedly"),
                }
            };
            if intent.state() == State::Exit {
                env.stopping();
            }
            run.close()?;
            reason
        })();
        // Even failed startup has dropped the job by now. A missing adapter
        // retains its exact lease. Poll with backoff until reinsert or stop.
        restore(env, intent, signal)?;
        if intent.state() == State::Exit {
            return result;
        }
        if phase == intent.state() {
            return result;
        }
        // Only a real suspend epoch followed by resume allows another claim.
    }
}
