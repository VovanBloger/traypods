//! Only backend linked into the test executable. All PnP identity, driver
//! packages, USB descriptors and radio data are fixtures. The private job,
//! message pipes, sockets, timers and worker crash are real Windows objects.
mod bus;
mod endurance;
pub(crate) mod metrics;
pub fn endurance() -> Result<()> {
    endurance::measure()
}
mod client;
pub mod restart;
#[cfg(test)]
mod tests;
use crate::{
    contract::{Profile, Target},
    controller::{Io, Op},
    net::Network,
    os::{self, Handle},
    recovery::{DriverState, Platform},
    supervisor::{Event, Running},
    Result,
};
use alloc::{rc::Rc, vec::Vec};
use core::cell::RefCell;
use traypods_aap::protocol::Mode;

#[derive(Clone)]
struct Fake {
    inner: Rc<RefCell<World>>,
}
struct World {
    #[cfg(test)]
    matrix_target: Option<Target>,
    state: DriverState,
    journal: Option<Vec<u8>>,
    writes: u32,
    changes: u32,
    returns: u32,
    bus: bus::Bus,
    fail_select: bool,
    class_fault: Option<DriverState>,
    inbox: bool,
    fail_virtual: bool,
    check_worker: bool,
    #[cfg(test)]
    wait_for_restart: bool,
}
impl Fake {
    fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(World {
                #[cfg(test)]
                matrix_target: None,
                state: DriverState::Original,
                journal: None,
                writes: 0,
                changes: 0,
                returns: 0,
                bus: bus::Bus::default(),
                fail_select: false,
                class_fault: None,
                inbox: false,
                fail_virtual: false,
                check_worker: false,
                #[cfg(test)]
                wait_for_restart: false,
            })),
        }
    }
    fn verify(&self) -> Result<()> {
        let v = self.inner.borrow();
        if v.journal.is_some()
            || v.state != DriverState::Original
            || v.changes != 1
            || v.returns != 1
            || v.writes
                != if !v.inbox {
                    2
                } else if v.fail_select
                    || matches!(
                        v.class_fault,
                        Some(DriverState::UsbClassOnly | DriverState::StoppedBridge)
                    )
                {
                    3
                } else {
                    4
                }
            || v.bus.imports != v.bus.ejects
            || v.bus.attached.is_some()
            || v.bus.tcp.is_some()
            || v.bus.retry.is_some()
        {
            return Err("incomplete restoration");
        }
        Ok(())
    }
}
impl Io for Fake {
    fn settle(&mut self, t: &crate::contract::Ticket) {
        self.inner.borrow_mut().bus.settle(t)
    }
    fn submit(&mut self, op: Op, b: &[u8], out: usize) -> Result<Vec<u8>> {
        self.inner.borrow_mut().bus.submit(op, b, out)
    }
}
impl Platform for Fake {
    fn stored(&self) -> Result<Option<Vec<u8>>> {
        #[cfg(test)]
        if self.inner.borrow().wait_for_restart {
            return Err("simulated deferred driver");
        }
        Ok(self.inner.borrow().journal.clone())
    }
    fn replace(&mut self, was: Option<&[u8]>, next: Option<&[u8]>) -> Result<()> {
        let mut w = self.inner.borrow_mut();
        if w.journal.as_deref() != was {
            return Err("journal changed");
        }
        if let Some(bytes) = next {
            let r = crate::contract::Record::parse(bytes)?;
            if let Some(prev) = was {
                if crate::contract::Record::parse(prev)?.successor(r.phase.clone())? != r {
                    return Err("phase error");
                }
            }
            w.inbox = r.target.inbox();
        }
        w.journal = next.map(|v| v.to_vec());
        w.writes += 1;
        Ok(())
    }
    fn observe(&self, _target: &Target) -> DriverState {
        #[cfg(test)]
        if self
            .inner
            .borrow()
            .matrix_target
            .as_ref()
            .is_some_and(|expected| expected != _target)
        {
            return DriverState::Foreign;
        }
        self.inner.borrow().state
    }
    fn preflight(&mut self, t: &Target) -> Result<()> {
        #[cfg(test)]
        if self.inner.borrow().matrix_target.is_some() {
            return (self.observe(t) == DriverState::Original)
                .then_some(())
                .ok_or("matrix identity mismatch");
        }
        if t.vid != 0x1234 || t.pid != 0x7001 || self.observe(t) != DriverState::Original {
            return Err("different test adapter");
        }
        Ok(())
    }
    fn virtual_ready(
        &mut self,
        r: &crate::contract::Record,
        port: u32,
        stop: &Handle,
        _: &Handle,
    ) -> Result<()> {
        let w = self.inner.borrow();
        if stop.signaled()?
            || w.fail_virtual
            || port != 7
            || w.state != DriverState::Bridge
            || w.bus.attached.as_ref() != Some(&r.ticket)
        {
            return Err("virtual Bluetooth driver did not start");
        }
        Ok(())
    }
    fn confirm_exit(&self, r: &crate::contract::Record) -> Result<()> {
        if self.inner.borrow().check_worker {
            r.worker.wait_for_exit()?
        }
        Ok(())
    }
    fn select(&mut self, r: &crate::contract::Record, from: DriverState) -> Result<()> {
        let check = || {
            if self.inner.borrow().journal.as_deref() != Some(&r.pack()) {
                return Err("stale binding");
            }
            Ok(())
        };
        crate::switch::commit(&mut SimChoice(self, from), from, r.target.inbox(), check)
    }
}
struct SimChoice<'a>(&'a Fake, DriverState);
impl crate::switch::Choice for SimChoice<'_> {
    fn fresh(&self) -> Result<DriverState> {
        Ok(self.0.inner.borrow().state)
    }
    fn select_class(&mut self) -> Result<()> {
        let mut w = self.0.inner.borrow_mut();
        if self.1 != DriverState::Original {
            w.state = DriverState::BluetoothClassOnly;
            if self.1 != DriverState::BluetoothClassOnly && w.class_fault == Some(w.state) {
                return Err("return interrupted");
            }
            return Ok(());
        }
        w.state = DriverState::UsbClassOnly;
        if w.class_fault == Some(w.state) {
            w.changes += 1;
            return Err("interrupted class switch");
        }
        Ok(())
    }
    fn install(&mut self) -> Result<()> {
        let mut w = self.0.inner.borrow_mut();
        if self.1 == DriverState::Original {
            w.changes += 1;
            w.state = DriverState::Bridge;
            if w.fail_select {
                return Err("partial PnP change");
            }
            if w.class_fault == Some(DriverState::StoppedBridge) {
                w.state = DriverState::StoppedBridge;
                return Err("WinUSB did not start");
            }
        } else {
            w.state = DriverState::Original;
            w.returns += 1;
        }
        Ok(())
    }
}
fn profile() -> Result<Profile> {
    with_sid(&os::actor(os::pid())?)
}
fn with_sid(sid: &str) -> Result<Profile> {
    Profile::parse(&format!(
        concat!(
            "TP-AAP-1\ninstance=USB\\VID_1234&PID_7001\\LABONLY\n",
            "container=00000000000000000000000000000001\nparent=USB\\ROOT_HUB30\\LAB\n",
            "interface=a5dcbf10653011d2901f00c04fb951ed\n",
            "original=bth.inf|BTHUSB|bthusb|000a000000010001\n",
            "bridge=winusb.inf|WINUSB|winusb|000a000065000001\n",
            "sid={}\nheadset=020000000001/200a\n"
        ),
        sid
    ))
}
fn path() -> Result<alloc::string::String> {
    Ok(format!(
        r"\\.\pipe\TrayPods.Aap.bench.{}.{:016x}",
        os::pid(),
        u64::from_le_bytes(os::random()?)
    ))
}
/// Link the offscreen desktop test to the real supervisor and its worker.
/// Only the mock backend is present. No public service pipe or device IDs.
#[cfg(not(test))]
pub fn menu_lab() -> Result<()> {
    use core::ptr::null_mut;
    use windows_sys::Win32::System::{
        Console::{GetStdHandle, STD_INPUT_HANDLE},
        Pipes::PeekNamedPipe,
    };
    let _net = Network::start()?;
    let stop = Handle::event(true)?;
    let name = path()?;
    let db = Fake::new();
    let mut run = Running::open(db.clone(), &profile()?, &name, 0, &stop)?;
    let socket = db
        .inner
        .borrow_mut()
        .bus
        .tcp
        .take()
        .ok_or("fixture socket")?;
    bus::enumerate(&socket)?;
    os::print(&format!("READY {name}\n"));
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let start = os::tick();
    let mut quit = false;
    while os::tick().saturating_sub(start) < 25_000 {
        if run.watch(&stop, 10)? != Event::Running {
            return Err("lost worker");
        }
        let mut n = 0;
        if unsafe { PeekNamedPipe(input, null_mut(), 0, null_mut(), &mut n, null_mut()) } == 0 {
            break;
        }
        if n == 0 {
            continue;
        }
        let mut b = [0];
        if os::read(input, &mut b)? != 1 {
            break;
        }
        match b[0] {
            b'Q' => {
                quit = true;
                break;
            }
            b'+' | b'-' => {
                bus::voice(&socket, b[0] == b'+')?;
                os::print("OK\n");
            }
            _ => break,
        }
    }
    run.close()?;
    db.verify()?;
    if !quit {
        return Err("desktop link stopped");
    }
    os::print("RETURNED\n");
    Ok(())
}

fn exercise(profile: &Profile, stop: &Handle, n: usize) -> Result<()> {
    let name = path()?;
    let db = Fake::new();
    let mut run = Running::open(db.clone(), profile, &name, 0, stop)?;
    let poll = |run: &mut Running<Fake>| match run.watch(stop, 0)? {
        Event::Running => Ok(()),
        _ => Err("lost heartbeat"),
    };
    os::print("USB/IP one-time import accepted, two ineligible peers refused\n");
    let socket = db
        .inner
        .borrow_mut()
        .bus
        .tcp
        .take()
        .ok_or("no fixture controller")?;
    bus::enumerate(&socket)?;
    poll(&mut run)?;
    os::print("virtual USB enumeration + HCI OK\n");
    client::reject(&name, false)?;
    client::malformed(&name)?;
    poll(&mut run)?;
    for (from, to) in [
        (Mode::Transparent, Mode::Cancel),
        (Mode::Cancel, Mode::Off),
        (Mode::Off, Mode::Transparent),
    ] {
        client::switch(&name, from, to)?;
        poll(&mut run)?;
    }
    os::print("three confirmed menu modes, unsolicited device and oversized message rejected\n");
    metrics::sample(&run.worker.process)?.print("active");
    bus::voice(&socket, true)?;
    client::reject(&name, true)?;
    for i in 0..n {
        bus::traffic(&socket, i)?;
        if i % 16 == 0 {
            poll(&mut run)?
        }
    }
    metrics::sample(&run.worker.process)?.print("after_traffic");
    bus::voice(&socket, false)?;
    client::switch(&name, Mode::Transparent, Mode::Off)?;
    os::print(&format!(
        "traffic ticks={} replies={} synthetic_voice_bytes_each={} in_call_command_blocked=true\n",
        n,
        n * 14,
        n * 51
    ));
    stop.signal()?;
    if run.watch(stop, 200)? != Event::Stop {
        return Err("stop not observed");
    }
    run.close()?;
    run.close()?;
    db.verify()?;
    os::print("stop, detach, exact return and second stop OK\n");
    Ok(())
}
fn fault(profile: &Profile, case: u32) -> Result<()> {
    let db = Fake::new();
    if case == 4 {
        db.inner.borrow_mut().bus.fail_reply = true;
    }
    if case == 5 {
        db.inner.borrow_mut().fail_select = true;
    }
    if case == 6 {
        db.inner.borrow_mut().fail_virtual = true;
    }
    let stop = Handle::event(true)?;
    let run = Running::open(db.clone(), profile, &path()?, case, &stop);
    match case {
        1 | 2 => {
            let mut r = run?;
            let t = os::tick();
            let event = loop {
                let e = r.watch(&stop, 500)?;
                if e != Event::Running {
                    break e;
                }
                if os::tick() - t > 7000 {
                    return Err("unbounded watchdog");
                }
            };
            if event
                != if case == 1 {
                    Event::Lost
                } else {
                    Event::Overdue
                }
            {
                return Err("wrong watchdog transition");
            }
            r.close()?;
            if !r.worker.process.signaled()? {
                return Err("worker still active");
            }
        }
        3..=6 if run.is_err() => {}
        7..=9 => {
            let state = match case {
                7 => DriverState::Absent,
                8 => DriverState::Transition,
                _ => DriverState::Foreign,
            };
            let mut r = run?;
            db.inner.borrow_mut().state = state;
            if r.watch(&stop, 2300)? != Event::Changed || r.close().is_ok() {
                return Err("unexpected binding ignored");
            }
            drop(r);
            if crate::recovery::replay(db.clone()).is_ok() {
                return Err("premature disarm");
            }
            {
                let w = db.inner.borrow();
                if w.returns != 0
                    || w.journal.is_none()
                    || w.state != state
                    || w.bus.attached.is_some()
                    || w.bus.retry.is_some()
                {
                    return Err("unrelated binding changed");
                }
            }
            if state == DriverState::Foreign {
                os::print(
                    "fault_case=9 manual_driver_preserved=true return_record_retained=true\n",
                );
                return Ok(());
            }
            db.inner.borrow_mut().state = DriverState::Bridge;
            crate::recovery::replay(db.clone())?;
        }
        10 => {
            let mut r = run?;
            drop(db.inner.borrow_mut().bus.tcp.take());
            let start = os::tick();
            loop {
                match r.watch(&stop, 700)? {
                    Event::Lost => break,
                    Event::Running if os::tick() - start < 2600 => continue,
                    _ => return Err("worker did not detect a dead controller"),
                }
            }
            r.close()?;
        }

        _ => return Err("missing fault"),
    }
    db.verify()?;
    os::print(&format!("fault_case={case} restored=true\n"));
    Ok(())
}
pub fn suite(full: bool) -> Result<()> {
    let _startup = Network::start()?;
    let profile = profile()?;
    os::print("TrayPods AAP Host / isolated fixture only\n");
    if !profile.target.inbox() {
        return Err("expected inbox fixture");
    }
    for cut in [
        DriverState::UsbClassOnly,
        DriverState::StoppedBridge,
        DriverState::BluetoothClassOnly,
    ] {
        let db = Fake::new();
        db.inner.borrow_mut().class_fault = Some(cut);
        let run = Running::open(db.clone(), &profile, &path()?, 0, &Handle::event(true)?);
        if cut == DriverState::BluetoothClassOnly {
            let mut active = run?;
            if active.close().is_ok() || db.observe(&profile.target) != cut {
                return Err("expected interrupted handback");
            }
            drop(active);
            crate::recovery::replay(db.clone())?;
        } else if run.is_ok() {
            return Err("partial state admitted worker");
        }
        db.verify()?;
    }
    os::print("inbox=true class_cuts=3 restored=true\n");
    exercise(
        &profile,
        &Handle::event(true)?,
        if full { 10000 } else { 48 },
    )?;
    if full {
        for n in 1..=10 {
            fault(&profile, n)?;
        }
        restart::supervisor_loss(&profile)?;
        restart::simulated_power(&profile)?;
    }
    #[cfg(not(test))]
    let (remaining, peak) = crate::runtime::usage();
    #[cfg(test)]
    let (remaining, peak) = (0, 0);
    os::print(&format!(
        "PASS synthetic=true heap_at_summary={remaining} rust_peak={peak}\n"
    ));
    Ok(())
}
