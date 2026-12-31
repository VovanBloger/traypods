//! Crash the actual synthetic supervisor without running Drop. Its inner
//! job must tear down the pump while the (outer) test job stays alive.
//! No shared Rust state crosses this boundary, only the journal bytes.
use super::{path, profile, DriverState, Event, Fake, Network, Platform, Profile, Running};
use crate::{
    contract::{Record, LIMIT},
    lifecycle::{Intent, Notice, State},
    os::{self, ok, Handle},
    process::{self, Task},
    recovery,
    service::{self, Environment},
    Result,
};
use core::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::System::{Console::*, JobObjects::IsProcessInJob, Pipes::*, Threading::*};

pub fn before_loss() -> Result<()> {
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let mut owner = 0;
    ok(
        unsafe { GetNamedPipeServerProcessId(input, &mut owner) },
        "fixture parent",
    )?;
    let mut start = [0u8; 8];
    if os::read(input, &mut start)? != 8
        || &start[..4] != b"TPC1"
        || start[4..] != owner.to_le_bytes()
    {
        return Err("fixture request");
    }
    let _net = Network::start()?;
    let db = Fake::new();
    let live = Running::open(db.clone(), &profile()?, &path()?, 0, &Handle::event(true)?)?;
    let bytes = db.stored()?.ok_or("claim not journalled")?;
    if db.observe(&live.path.record.target) != DriverState::Bridge
        || db.inner.borrow().bus.attached.as_ref() != Some(&live.path.record.ticket)
        || live.worker.process.signaled()?
        || bytes != live.path.record.pack()
    {
        return Err("unready fixture");
    }
    os::write(unsafe { GetStdHandle(STD_OUTPUT_HANDLE) }, &bytes)?;
    let mut go = [0u8; 1];
    if os::read(input, &mut go)? != 1 || go[0] != 1 {
        return Err("no crash request");
    }
    unsafe { ExitProcess(92) }
}
pub fn supervisor_loss(p: &Profile) -> Result<()> {
    let outer = process::job(2)?;
    let (input, begin) = process::pipe()?;
    let (status, output) = process::pipe()?;
    let parent = process::spawn(&outer, &[input.0, output.0], Task::CrashFixture)?;
    drop((input, output));
    let mut start = *b"TPC1\0\0\0\0";
    start[4..].copy_from_slice(&os::pid().to_le_bytes());
    os::write(begin.0, &start)?;
    let deadline = os::tick() + 12000;
    let mut v = vec![0; LIMIT];
    loop {
        let mut n = 0;
        ok(
            unsafe { PeekNamedPipe(status.0, null_mut(), 0, null_mut(), &mut n, null_mut()) },
            "no snapshot",
        )?;
        if n > 0 {
            if n > LIMIT as u32 {
                return Err("unexpected snapshot size");
            }
            let read = os::read(status.0, &mut v)?;
            v.truncate(read);
            break;
        }
        if os::tick() >= deadline || os::wait(&[parent.0], 20)?.is_some() {
            return Err("no owner receipt");
        }
    }
    let r = Record::parse(&v)?;
    if r.target != p.target {
        return Err("unexpected fixture target");
    }
    let pump = Handle::take(unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            r.worker.pid,
        )
    })?;
    let mut member = 0;
    ok(
        unsafe { IsProcessInJob(pump.0, outer.0, &mut member) },
        "job membership",
    )?;
    if member == 0 || pump.signaled()? || os::ProcessRef::read(&pump)? != r.worker {
        return Err("not our live child");
    }
    os::write(begin.0, &[1])?;
    if os::wait(&[parent.0], 3000)?.is_none() {
        return Err("owner loss timed out");
    }
    let mut code = 0;
    ok(
        unsafe { GetExitCodeProcess(parent.0, &mut code) },
        "supervisor status",
    )?;
    if code != 92 {
        return Err("wrong loss code");
    }
    // Recover the same fixture from its durable contents, without borrowing
    // its RAM. The virtual adapter is still listed when the fresh owner starts.
    let db = Fake::new();
    {
        let mut w = db.inner.borrow_mut();
        w.state = DriverState::Bridge;
        w.journal = Some(v);
        w.check_worker = true;
        w.changes = 1;
        w.inbox = true;
        w.writes = 2;
        w.bus.imports = 1;
        w.bus.attached = Some(r.ticket);
    }
    let ctl = Intent::new();
    let dispatcher = Fixture {
        db: db.clone(),
        plan: None,
        intent: &ctl,
        first: RefCell::new(None),
    };
    service::serve(&dispatcher, &ctl, &Handle::event(true)?, &path()?)?;
    if !pump.signaled()? {
        return Err("orphan worker");
    }
    recovery::replay(db)?.verify()?;
    os::print("abrupt supervisor exit, inner job reaped live pump, cold replay twice OK\n");
    Ok(())
}

struct Fixture<'a> {
    db: Fake,
    plan: Option<&'a Profile>,
    intent: &'a Intent,
    first: RefCell<Option<Record>>,
}
impl Environment for Fixture<'_> {
    type Backend = Fake;
    fn open(&self) -> Result<Fake> {
        Ok(self.db.clone())
    }
    fn plan(&self, _: &Fake) -> Result<Profile> {
        self.plan.cloned().ok_or("no plan in crash recovery")
    }
    fn serving(&self) -> Result<()> {
        Ok(())
    }
    fn stopping(&self) {}
    fn wait(&self, signal: &Handle, ms: u32) -> Result<()> {
        if ms != u32::MAX || self.intent.state() != State::Asleep {
            return Err("unplanned recovery retry");
        }
        self.db.verify()?;
        if !self.intent.notify(Notice::Resume)
            || self.intent.notify(Notice::Resume)
            || self.intent.state() != State::Ready(1)
        {
            return Err("resume epochs");
        }
        signal.signal()
    }
    fn watch(&self, run: &mut Running<Fake>, signal: &Handle) -> Result<Event> {
        let mut first = self.first.borrow_mut();
        if let Some(prev) = first.as_ref() {
            if run.path.record.ticket.bus == prev.ticket.bus
                || run.path.record.serial == prev.serial
            {
                return Err("grant reused");
            }
            if !self.intent.notify(Notice::Stop)
                || self.intent.notify(Notice::Resume)
                || self.intent.state() != State::Exit
            {
                return Err("stop superseded");
            }
        } else {
            *first = Some(run.path.record.clone());
            if !self.intent.notify(Notice::Suspend) || self.intent.state() != State::Asleep {
                return Err("suspend logic");
            }
        }
        signal.signal()?;
        run.watch(signal, 0)
    }
}
pub fn simulated_power(profile: &Profile) -> Result<()> {
    let ctl = Intent::new();
    let fixture = Fixture {
        db: Fake::new(),
        plan: Some(profile),
        intent: &ctl,
        first: RefCell::new(None),
    };
    service::serve(&fixture, &ctl, &Handle::event(true)?, &path()?)?;
    let w = fixture.db.inner.borrow();
    if w.journal.is_some()
        || w.state != DriverState::Original
        || (w.changes, w.returns, w.writes, w.bus.imports, w.bus.ejects) != (2, 2, 8, 2, 2)
    {
        return Err("resume did not hand back both leases");
    }
    os::print("simulated suspend/resume renewed ticket, duplicate wake ignored, stop won OK\n");
    Ok(())
}
