use super::*;

#[test]
fn journal_must_commit_before_claim_and_is_not_rewritten_on_pulses() {
    let db = Fake::new();
    let mut s = Supervisor::default();
    let mut path = ReturnPath::new(db.clone(), record());
    let mut lease = path.start(&mut s, 0).unwrap();
    path.worker_started();
    for t in (600..=60000).step_by(600) {
        s.heartbeat(&mut path, &mut lease, t).unwrap();
    }
    assert_eq!(db.inner.borrow().writes, 1);
    assert_eq!(path.handback(&mut s, 60000), Err(Fault::Busy));
    assert_eq!(db.inner.borrow().state, DriverState::Bridge);
    path.worker_gone();
    assert_eq!(path.handback(&mut s, 60000), Ok(Outcome::Restored));
    assert_eq!(path.handback(&mut s, 60000), Ok(Outcome::Clean));
    db.verify().unwrap();
}
#[test]
fn failed_or_changed_arm_does_not_switch_the_driver() {
    for data in [vec![], vec![0xff; LIMIT], record().pack()] {
        let db = Fake::new();
        db.inner.borrow_mut().journal = Some(data.clone());
        let mut p = ReturnPath::new(db.clone(), record());
        assert_eq!(p.start(&mut Supervisor::default(), 0), Err(Fault::Busy));
        let w = db.inner.borrow();
        assert_eq!(w.changes, 0);
        assert_eq!(w.journal.as_ref(), Some(&data));
    }
}
#[test]
fn partial_claim_rolls_back_before_startup_returns() {
    let db = Fake::new();
    db.inner.borrow_mut().fail_select = true;
    let mut p = ReturnPath::new(db.clone(), record());
    assert_eq!(p.start(&mut Supervisor::default(), 0), Err(Fault::Claim));
    db.verify().unwrap()
}
#[test]
fn unplug_then_reinsert_restores_without_plan_or_old_process_clock() {
    for state in [DriverState::Absent, DriverState::Transition] {
        let (db, r) = active();
        db.inner.borrow_mut().state = state;
        assert!(recovery::replay(db.clone()).is_err());
        assert_eq!(db.inner.borrow().journal.as_ref(), Some(&r.pack()));
        assert_eq!(db.inner.borrow().returns, 0);
        assert!(db.inner.borrow().bus.attached.is_none());
        db.inner.borrow_mut().state = DriverState::Bridge;
        recovery::replay(db).unwrap().verify().unwrap();
    }
}
#[test]
fn unrelated_driver_is_preserved_on_shutdown_and_restart() {
    let (db, r) = active();
    db.inner.borrow_mut().state = DriverState::Foreign;
    assert!(recovery::replay(db.clone()).is_err());
    let w = db.inner.borrow();
    assert_eq!((w.state, w.returns, w.writes), (DriverState::Foreign, 0, 1));
    assert_eq!(w.journal.as_ref(), Some(&r.pack()));
}
#[test]
fn already_restored_snapshot_is_only_cleared() {
    let (db, _) = active();
    db.inner.borrow_mut().state = DriverState::Original;
    recovery::replay(db.clone()).unwrap();
    recovery::replay(db.clone()).unwrap();
    let w = db.inner.borrow();
    assert!(w.journal.is_none());
    assert_eq!((w.returns, w.writes, w.bus.ejects), (0, 2, 1));
}
#[test]
fn damaged_record_cannot_drive_pnp_or_discard_a_claim() {
    let (db, _) = active();
    db.inner.borrow_mut().journal.as_mut().unwrap()[7] ^= 1;
    let bytes = db.stored().unwrap();
    assert!(recovery::replay(db.clone()).is_err());
    assert_eq!(db.stored().unwrap(), bytes);
    let w = db.inner.borrow();
    assert_eq!((w.returns, w.writes, w.bus.ejects), (0, 1, 0));
}
#[test]
fn replacement_generation_blocks_both_driver_and_port_changes() {
    let (db, mut r) = active();
    let mut p = ReturnPath::new(db.clone(), r.clone());
    r.serial = NonZeroU64::new(14).unwrap();
    db.inner.borrow_mut().journal = Some(r.pack());
    assert_eq!(
        p.handback(&mut Supervisor::default(), 0),
        Err(Fault::Conflict)
    );
    let w = db.inner.borrow();
    assert_eq!((w.returns, w.writes, w.bus.ejects), (0, 1, 0));
}
#[test]
fn expired_worker_cannot_renew_or_force_restore_while_still_alive() {
    let db = Fake::new();
    let mut s = Supervisor::default();
    let mut p = ReturnPath::new(db.clone(), record());
    let mut lease = p.start(&mut s, 0).unwrap();
    p.worker_started();
    let late = lease.until + 1;
    assert!(s.heartbeat(&mut p, &mut lease, late).is_err());
    assert_eq!(db.inner.borrow().returns, 0);
    p.worker_gone();
    assert_eq!(p.handback(&mut s, late), Ok(Outcome::Restored));
    db.verify().unwrap()
}
#[test]
fn controller_failure_cannot_block_physical_return_or_erase_journal() {
    let (db, r) = active();
    // Same bus identifier at a conflicting local endpoint. No controller
    // operation may hit it. Recovery of the physical driver is independent.
    db.inner.borrow_mut().bus.attached.as_mut().unwrap().port += 1;
    assert!(recovery::replay(db.clone()).is_err());
    {
        let w = db.inner.borrow();
        assert_eq!(
            (w.state, w.returns, w.bus.ejects),
            (DriverState::Original, 1, 0)
        );
        assert_eq!(w.journal.as_ref(), Some(&r.pack()));
    }
    db.inner.borrow_mut().bus.attached = Some(r.ticket);
    recovery::replay(db).unwrap().verify().unwrap();
}

#[test]
fn deferred_windows_change_cannot_disarm_on_apparent_original() {
    let (db, r) = active();
    db.inner.borrow_mut().state = DriverState::Original;
    db.inner.borrow_mut().wait_for_restart = true;
    assert!(recovery::replay(db.clone()).is_err());
    assert_eq!(db.inner.borrow().journal.as_ref(), Some(&r.pack()));
    db.inner.borrow_mut().state = DriverState::Bridge;
    db.inner.borrow_mut().wait_for_restart = false;
    recovery::replay(db).unwrap().verify().unwrap();
}
#[test]
fn missing_active_journal_is_not_a_successful_return() {
    let db = Fake::new();
    let mut s = Supervisor::default();
    let mut p = ReturnPath::new(db.clone(), record());
    p.start(&mut s, 0).unwrap();
    db.inner.borrow_mut().journal = None;
    assert_eq!(p.handback(&mut s, 1), Err(Fault::Journal));
    assert_eq!(db.inner.borrow().returns, 0);
}
