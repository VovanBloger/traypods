use super::*;
use crate::lab::{device, id, Machine, Radio};
#[test]
fn no_claim_without_a_verified_restore_record_or_on_a_different_instance() {
    let mut h = Machine::new();
    let mut w = Supervisor::default();
    let mut other = device();
    other.device = id(1200);
    assert_eq!(w.start(&mut h, other, id(1), 0), Err(Fault::WrongAdapter));
    h.block_write = true;
    assert_eq!(w.start(&mut h, device(), id(1), 0), Err(Fault::Journal));
    assert_eq!(h.claims, 0);
    assert_eq!(h.binding(device()), Binding::Original);
    assert!(h.record().unwrap().is_none());
}
#[test]
fn partially_failed_claim_is_rolled_back_and_never_arms_a_second_owner() {
    let mut h = Machine::new();
    let mut w = Supervisor::default();
    h.fault_claim = true;
    assert_eq!(w.start(&mut h, device(), id(1), 0), Err(Fault::Claim));
    assert_eq!((h.claims, h.restores), (1, 1));
    assert_eq!(h.record().unwrap(), None);
    h.fault_claim = false;
    let mut l = w.start(&mut h, device(), id(2), 0).unwrap();
    assert_eq!(w.start(&mut h, device(), id(3), 0), Err(Fault::Busy));
    w.heartbeat(&mut h, &mut l, 2200).unwrap();
    assert_eq!(w.check(&mut h, 3300, false), Ok(Outcome::Watching));
    assert_eq!(w.check(&mut h, 5200, false), Ok(Outcome::Restored));
    assert_eq!(w.heartbeat(&mut h, &mut l, 5300), Err(Fault::Stale));
    assert_eq!(w.check(&mut h, 5400, false), Ok(Outcome::Clean));
}
#[test]
fn restart_before_lease_expiry_replays_only_the_recorded_driver() {
    let mut h = Machine::new();
    let l = Supervisor::default()
        .start(&mut h, device(), id(11), 4000)
        .unwrap();
    let mut other = Supervisor::default();
    assert_eq!(other.check(&mut h, 0, true), Ok(Outcome::Restored));
    assert_eq!(h.binding(l.target), Binding::Original);
    assert_eq!(other.start(&mut h, device(), id(11), 0), Err(Fault::Stale));
    let now = other.start(&mut h, device(), id(12), 1).unwrap();
    assert_eq!(other.recover(&mut h, l), Err(Fault::Stale));
    assert_eq!(h.binding(device()), Binding::Owned(now.generation));
}
#[test]
fn missing_or_manually_changed_binding_never_touches_the_other_radio() {
    let mut h = Machine::new();
    let mut w = Supervisor::default();
    let l = w.start(&mut h, device(), id(1), 10).unwrap();
    h.current = Binding::Missing;
    assert_eq!(w.check(&mut h, 20, false), Ok(Outcome::WaitingForDevice));
    h.current = Binding::Other;
    assert_eq!(w.check(&mut h, 21, false), Err(Fault::Retry));
    assert_eq!(w.check(&mut h, 1020, false), Ok(Outcome::ChangedByOwner));
    assert_eq!(h.record().unwrap(), Some(l));
    assert_eq!(h.restores, 0);
    h.current = Binding::Owned(l.generation);
    assert_eq!(w.check(&mut h, 2021, false), Ok(Outcome::Restored));
}
#[test]
fn failed_restore_is_retried_at_a_bounded_rate_and_only_disarmed_after_verification() {
    let mut h = Machine::new();
    let mut w = Supervisor::default();
    let l = w.start(&mut h, device(), id(1), 0).unwrap();
    h.fail_restore = true;
    assert_eq!(w.check(&mut h, 3000, false), Err(Fault::Verify));
    assert_eq!(w.check(&mut h, 3500, false), Err(Fault::Retry));
    assert_eq!(h.record().unwrap(), Some(l));
    h.fail_restore = false;
    h.block_write = true;
    assert_eq!(w.check(&mut h, 4000, false), Err(Fault::Journal));
    assert_eq!(h.binding(device()), Binding::Original);
    h.block_write = false;
    assert_eq!(w.check(&mut h, 5000, false), Ok(Outcome::Restored));
    assert_eq!(h.restores, 1);
}
#[test]
fn suspension_stops_pending_io_and_resume_begins_with_a_fresh_link() {
    let mut h = Machine::new();
    let mut w = Supervisor::default();
    for n in 1..=50 {
        let lease = w.start(&mut h, device(), id(n), n * 100).unwrap();
        let mut s = Session::new(Radio::new(), n * 100);
        crate::lab::attach(&mut s, n * 100).unwrap();
        let p = s.attached().unwrap();
        p.handle_usbip_command(crate::lab::input(42, 2)).unwrap();
        assert_eq!(p.pending_count(), 1);
        assert_eq!(
            w.stop(&mut h, lease, &mut s, Stop::Suspend),
            Ok(Outcome::Restored)
        );
        assert!(s.attached().is_none());
        assert!(s.step(&[], n * 100 + 1).is_err());
        assert_eq!(h.binding(device()), Binding::Original);
    }
    assert_eq!((h.claims, h.restores), (50, 50));
}
