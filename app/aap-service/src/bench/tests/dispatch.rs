//! The shared service loop must never read Plan, request a menu or start
//! another child when all that is needed is recovery.
use super::*;
use crate::{
    os::Handle,
    service::{self, Environment},
};
use core::cell::{Cell, RefCell};
struct Reboot<'a> {
    db: Fake,
    intent: &'a Intent,
    retry: RefCell<Vec<u32>>,
    at: usize,
    reads: Cell<u32>,
}
impl<'a> Reboot<'a> {
    fn new(db: Fake, intent: &'a Intent, at: usize) -> Self {
        Self {
            db,
            intent,
            retry: RefCell::new(Vec::new()),
            at,
            reads: Cell::new(0),
        }
    }
    fn serve(&self) -> Result<()> {
        let signal = Handle::event(true)?;
        let result = service::serve(self, self.intent, &signal, "");
        assert_eq!(self.reads.get(), 0);
        result
    }
}
impl Environment for Reboot<'_> {
    type Backend = Fake;
    fn open(&self) -> Result<Fake> {
        Ok(self.db.clone())
    }
    fn plan(&self, _: &Fake) -> Result<Profile> {
        self.reads.set(self.reads.get() + 1);
        Err("no configuration")
    }
    fn serving(&self) -> Result<()> {
        Ok(())
    }
    fn stopping(&self) {}
    fn wait(&self, signal: &Handle, ms: u32) -> Result<()> {
        let mut log = self.retry.borrow_mut();
        assert!(log.len() < 10, "looping on a driver mismatch");
        log.push(ms);
        if self.at == 0 {
            self.intent.notify(Notice::Stop);
            signal.signal()?;
        } else if self.at == log.len() {
            self.db.inner.borrow_mut().state = DriverState::Bridge;
        }
        Ok(())
    }
}
#[test]
fn absent_at_boot_reappears_and_is_restored_automatically() {
    let (db, _) = active();
    db.inner.borrow_mut().state = DriverState::Absent;
    let intent = Intent::new();
    let env = Reboot::new(db, &intent, 8);
    env.serve().unwrap();
    assert_eq!(
        &*env.retry.borrow(),
        &[1000, 2000, 4000, 8000, 16000, 32000, 60000, 60000]
    );
    env.db.verify().unwrap();
}
#[test]
fn shutdown_during_missing_device_does_not_drop_the_only_record() {
    let (db, r) = active();
    db.inner.borrow_mut().state = DriverState::Absent;
    let intent = Intent::new();
    let env = Reboot::new(db, &intent, 0);
    assert_eq!(env.serve(), Err("recovery pending at shutdown"));
    assert_eq!(env.db.stored().unwrap(), Some(r.pack()));
    assert_eq!(&*env.retry.borrow(), &[1000]);
}
#[test]
fn conflicting_driver_avoids_both_immediate_and_delayed_rebinding() {
    let (db, r) = active();
    db.inner.borrow_mut().state = DriverState::Foreign;
    let intent = Intent::new();
    let env = Reboot::new(db, &intent, 2);
    assert_eq!(env.serve(), Err("manual binding retained"));
    assert!(env.retry.borrow().is_empty());
    assert_eq!(env.db.stored().unwrap(), Some(r.pack()));
    assert_eq!(env.db.observe(&r.target), DriverState::Foreign);
}
#[test]
fn unresolved_controller_cleanup_is_bounded_and_physical_return_is_once() {
    let (db, r) = active();
    db.inner.borrow_mut().bus.attached.as_mut().unwrap().port += 1;
    let intent = Intent::new();
    let env = Reboot::new(db, &intent, 8);
    assert_eq!(env.serve(), Err("recovery pending"));
    assert_eq!(&*env.retry.borrow(), &[1000, 2000]);
    assert_eq!(env.db.observe(&r.target), DriverState::Original);
    assert_eq!(env.db.inner.borrow().returns, 1);
}

#[test]
fn present_but_disabled_never_forces_install_or_polls_forever() {
    let (db, r) = active();
    db.inner.borrow_mut().state = DriverState::Transition;
    let intent = Intent::new();
    let env = Reboot::new(db, &intent, 9);
    assert_eq!(env.serve(), Err("recovery pending"));
    assert_eq!(&*env.retry.borrow(), &[1000, 2000]);
    assert_eq!(env.db.stored().unwrap(), Some(r.pack()));
    assert_eq!(env.db.inner.borrow().returns, 0);
}
