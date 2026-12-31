use super::*;
use crate::{
    contract::Phase,
    switch::{commit, Choice},
};
use core::cell::Cell;
use DriverState::*;

#[test]
fn published_inf_name_is_bound_to_system_and_store() {
    for base in ["winusb.inf", "oem19.inf"] {
        let sys = format!(r"D:\WINNT\INF\{base}");
        let store = format!(r"D:\WINNT\System32\DriverStore\FileRepository\fixture\{base}");
        for name in [base, sys.as_str()] {
            for path in [&sys, &store] {
                assert!(identity::published_match(
                    name,
                    base,
                    &sys,
                    path,
                    &store,
                    &store.to_ascii_uppercase()
                ));
                assert!(!identity::published_match(
                    name, base, &sys, path, &store, "other"
                ));
            }
            assert!(!identity::published_match(
                name,
                base,
                &sys,
                r"D:\Foreign\winusb.inf",
                &store,
                &store
            ));
        }
        for bad in [
            format!(r"D:\Other\{base}"),
            format!(r"..\{base}"),
            format!("{base}.tmp"),
            String::new(),
        ] {
            assert!(!identity::published_match(
                &bad, base, &sys, &sys, &store, &store
            ));
        }
    }
}

pub(super) fn inbox() -> Record {
    let mut r = record();
    r.target = with_sid("S-1-5-21-10-20-30-1001").unwrap().target;
    r
}

#[test]
fn exact_inbox_only_on_whole_usb_radios() {
    let p = with_sid("S-1-5-21-10-20-30-1001").unwrap();
    let s = p.pack();
    assert!(p.target.inbox());
    for (from, to) in [
        (r"7001\LABONLY", r"7001&MI_00\LABONLY"),
        ("ROOT_HUB30", "OTHER_HUB"),
        ("winusb.inf", "other.inf"),
        ("winusb.inf", "WinUSB.inf"),
        ("bth.inf", "winusb.inf"),
        ("|WINUSB|", "|WINUSB_LowerFilter|"),
        ("|WINUSB|", "|ADB|"),
        ("|WINUSB|", "|BILLBOARD|"),
        ("a5dcbf10", "a5dcbf11"),
        ("000a000065000001", "0000000000000000"),
    ] {
        assert_ne!(s.replace(from, to), s);
        assert!(Profile::parse(&s.replace(from, to)).is_err(), "{to}");
    }
}
#[test]
fn class_only_has_a_narrow_identity() {
    let t = inbox().target;
    let mut s = Snapshot {
        instance: &t.instance,
        parent: &t.parent,
        container: t.container,
        driver: None,
        unconfigured: false,
        class: identity::USB_DEVICE,
        started: false,
    };
    assert_eq!(s.classify(&t), UsbClassOnly);
    s.driver = Some(&t.original);
    assert_eq!(s.classify(&t), UsbClassOnly);
    s.class = identity::BLUETOOTH;
    assert_eq!(s.classify(&t), Transition);
    s.unconfigured = true;
    assert_eq!(s.classify(&t), BluetoothClassOnly);
    s.unconfigured = false;
    s.class = identity::USB_DEVICE;
    s.driver = Some(&t.bridge);
    assert_eq!(s.classify(&t), StoppedBridge);
    s.started = true;
    assert_eq!(s.classify(&t), Bridge);
    s.class = identity::BLUETOOTH;
    assert_eq!(s.classify(&t), BluetoothClassOnly);
    s.driver = None;
    assert_eq!(s.classify(&t), BluetoothClassOnly);
    for i in 0..3 {
        let mut other = t.clone();
        match i {
            0 => other.instance.push('1'),
            1 => other.parent.push('2'),
            _ => other.container += 1,
        }
        assert_eq!(s.classify(&other), Foreign);
    }
    s.class = 4;
    assert_eq!(s.classify(&t), Foreign);
    let mut wrong = t.bridge.clone();
    wrong.version += 1;
    s.driver = Some(&wrong);
    s.class = identity::USB_DEVICE;
    assert_eq!(s.classify(&t), Foreign);
}
#[test]
fn journal_can_advance_but_never_rearm() {
    let r = inbox();
    let live = r.successor(Phase::Live).unwrap();
    let ret = live.successor(Phase::Return).unwrap();
    assert_eq!(r.successor(Phase::Return).unwrap(), ret);
    for item in [&r, &live, &ret] {
        assert_eq!(&Record::parse(&item.pack()).unwrap(), item);
        assert!(item.successor(Phase::Claim).is_err());
        let mut torn = item.pack();
        torn[13] ^= 1;
        assert!(Record::parse(&torn).is_err());
    }
    assert!(live.successor(Phase::Live).is_err());
    assert!(ret.successor(Phase::Live).is_err());
    assert!(ret.successor(Phase::Return).is_err());
    assert!(record().successor(Phase::Live).is_err());
}
#[test]
fn replay_requires_matching_phase_not_just_a_missing_driver() {
    for phase in [Phase::Claim, Phase::Live, Phase::Return] {
        for state in [
            UsbClassOnly,
            BluetoothClassOnly,
            StoppedBridge,
            Bridge,
            Foreign,
            Absent,
            Transition,
        ] {
            let mut r = inbox();
            r.phase = phase.clone();
            let db = Fake::new();
            {
                let mut w = db.inner.borrow_mut();
                w.state = state;
                w.journal = Some(r.pack());
            }
            let expected = matches!(state, Bridge | StoppedBridge)
                || (state == UsbClassOnly && phase != Phase::Live)
                || (state == BluetoothClassOnly && phase == Phase::Return);
            assert_eq!(
                recovery::replay(db.clone()).is_ok(),
                expected,
                "{phase:?}/{state:?}"
            );
            assert_eq!(db.inner.borrow().returns, u32::from(expected));
            assert_eq!(
                db.stored().unwrap(),
                if expected { None } else { Some(r.pack()) }
            );
        }
    }
}
#[test]
fn live_worker_cannot_keep_or_repair_partial_binding() {
    for state in [StoppedBridge, UsbClassOnly, BluetoothClassOnly] {
        let db = Fake::new();
        let mut guard = Supervisor::default();
        let mut path = ReturnPath::new(db.clone(), inbox());
        let mut lease = path.start(&mut guard, 0).unwrap();
        assert_eq!(path.record.phase, Phase::Live);
        path.worker_started();
        db.inner.borrow_mut().state = state;
        assert!(guard.heartbeat(&mut path, &mut lease, 1).is_err());
        assert_eq!(db.inner.borrow().returns, 0);
        path.worker_gone();
        if state == StoppedBridge {
            assert_eq!(path.handback(&mut guard, 2), Ok(Outcome::Restored));
        } else {
            assert!(recovery::replay(db.clone()).is_err());
            assert_eq!(db.inner.borrow().returns, 0);
        }
    }
}
struct Race {
    read: Cell<usize>,
    after: DriverState,
    selected: bool,
    installed: bool,
}
impl Choice for Race {
    fn fresh(&self) -> Result<DriverState> {
        self.read.set(self.read.get() + 1);
        Ok(if self.selected { self.after } else { Original })
    }
    fn select_class(&mut self) -> Result<()> {
        self.selected = true;
        Ok(())
    }
    fn install(&mut self) -> Result<()> {
        self.installed = true;
        Ok(())
    }
}
#[test]
fn compare_identity_and_journal_again_after_selection() {
    for after in [
        Original,
        UsbClassOnly,
        Foreign,
        Absent,
        Transition,
        BluetoothClassOnly,
        StoppedBridge,
        Bridge,
    ] {
        for lose_journal in 0..3 {
            let mut c = Race {
                read: Cell::new(0),
                after,
                selected: false,
                installed: false,
            };
            let calls = Cell::new(0);
            let result = commit(&mut c, Original, true, || {
                calls.set(calls.get() + 1);
                if calls.get() == lose_journal {
                    Err("replaced")
                } else {
                    Ok(())
                }
            });
            let accept = matches!(after, Original | UsbClassOnly) && lose_journal == 0;
            assert_eq!(result.is_ok(), accept);
            assert_eq!(c.installed, accept);
            assert_eq!(c.selected, lose_journal != 1);
            assert_eq!(c.read.get(), if c.selected { 2 } else { 1 });
        }
    }
}

#[test]
fn match_complete_hardware_ids_only_within_reported_bounds() {
    let id = os::wide(r"USB\MS_COMP_WINUSB");
    let len = id.len() as u32;
    let model = identity::model_id(&id, len, 0).unwrap();
    for n in [0, 1, len - 1, len + 1, u32::MAX] {
        assert!(identity::model_id(&id, n, 0).is_none());
    }
    assert!(identity::model_id(&id, len, 1).is_none());
    assert!(identity::model_id(&id, len, u32::MAX).is_none());
    let ids = os::wide("USB\\X\0usb\\ms_comp_winusb\0");
    assert!(identity::bus_id(model, &ids));
    assert!(!identity::bus_id(model, &ids[1..ids.len() - 1]));
    assert!(!identity::bus_id(
        model,
        &os::wide("USB\\MS_COMP_WINUSB_extra\0")
    ));
    assert!(!identity::bus_id(model, &os::wide("USB\\MS_COMP_WIN\0")));
    assert!(identity::model_id(&ids, ids.len() as u32, 0).is_none());
}

#[test]
fn reverse_selection_does_not_overwrite_a_new_owner() {
    struct Rebind(DriverState, DriverState, bool, bool);
    impl Choice for Rebind {
        fn fresh(&self) -> Result<DriverState> {
            Ok(if self.2 { self.1 } else { self.0 })
        }
        fn select_class(&mut self) -> Result<()> {
            self.2 = true;
            Ok(())
        }
        fn install(&mut self) -> Result<()> {
            self.3 = true;
            Ok(())
        }
    }
    for from in [Bridge, StoppedBridge, UsbClassOnly, BluetoothClassOnly] {
        for next in [
            Bridge,
            StoppedBridge,
            Original,
            BluetoothClassOnly,
            UsbClassOnly,
            Absent,
            Foreign,
            Transition,
        ] {
            let mut r = Rebind(from, next, false, false);
            assert_eq!(
                commit(&mut r, from, true, || Ok(())).is_ok(),
                next == from || next == BluetoothClassOnly || next == Original
            );
            assert_eq!(r.3, next == from || next == BluetoothClassOnly);
        }
    }
}
