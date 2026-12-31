use super::{with_sid, DriverState, Fake, Io, Op, Platform, Profile};
use crate::{
    contract::{Record, Ticket, LIMIT},
    controller,
    identity::{self, Snapshot},
    lifecycle::{recovery_policy, Intent, Notice, State},
    os::{self, ProcessRef},
    recovery::{self, ReturnPath},
    Result,
};
use core::num::NonZeroU64;
use traypods_aap::guard::{Fault, Outcome, Supervisor};

mod dispatch;
mod durability;
mod inbox;
mod matrix;
fn plan() -> Profile {
    let inbox = with_sid("S-1-5-21-10-20-30-1001").unwrap();
    Profile::parse(
        &inbox
            .pack()
            .replace(
                "a5dcbf10653011d2901f00c04fb951ed",
                "00000000000000000000000000000002",
            )
            .replace(
                "winusb.inf|WINUSB|winusb|000a000065000001",
                "oem144.inf|LabStub|winusb|000a000000010002",
            ),
    )
    .unwrap()
}
fn record() -> Record {
    Record {
        phase: crate::contract::Phase::Claim,
        target: plan().target,
        ticket: Ticket::check(42001, "T0123456789abcdef1234567890abcd").unwrap(),
        serial: NonZeroU64::new(13).unwrap(),
        worker: ProcessRef {
            pid: 7312,
            created: 123456789,
        },
    }
}
fn active() -> (Fake, Record) {
    let db = Fake::new();
    let r = record();
    {
        let mut w = db.inner.borrow_mut();
        w.state = DriverState::Bridge;
        w.journal = Some(r.pack());
        w.changes = 1;
        w.writes = 1;
        w.bus.imports = 1;
        w.bus.attached = Some(r.ticket.clone());
    }
    (db, r)
}

#[test]
fn canonical_user_plan_is_bounded_and_has_no_implicit_defaults() {
    let p = plan();
    let text = p.pack();
    let parsed = Profile::parse(&text).unwrap();
    assert_eq!(parsed.allowed().unwrap().len(), 1);
    assert_eq!(parsed.target.vid, 0x1234);
    assert_eq!(parsed.target.pid, 0x7001);
    assert_eq!(
        parsed.target.original.version,
        identity::version("10.0.1.1").unwrap()
    );
    for n in 0..text.len() {
        assert!(Profile::parse(&text[..n]).is_err())
    }
    assert!(Profile::parse(&(text.clone() + &"x".repeat(LIMIT))).is_err());
    assert!(Profile::parse(&(text.clone() + "alias=x\n")).is_err());
    assert!(Profile::parse(&text.replace('\n', "\r\n")).is_err());
}
#[test]
fn refuses_paths_foreign_classes_privileged_sids_and_raw_commands() {
    let s = plan().pack();
    for (from, to) in [
        ("USB\\VID_", "PCI\\VID_"),
        ("USB\\ROOT_HUB30", "SWD\\ROOT_HUB30"),
        ("VID_1234", "VID_0000"),
        ("7001", "0000"),
        ("oem144.inf", "oem.inf"),
        ("oem144.inf", r"..\oem144.inf"),
        ("bth.inf", "//host/a.inf"),
        ("BTHUSB", "a;$cmd"),
        ("bthusb", "disk"),
        ("winusb", "bthusb"),
        ("10001\nbridge", "1000A\nbridge"),
        ("S-1-5-21-10-20-30-1001", "S-1-5-18"),
        ("S-1-5-21-10-20-30-1001", "S-1-5-21-999"),
        ("1001\nheadset", "1001\0\nheadset"),
        ("1001\nheadset", "1001)(A;;GA;;;WD)\nheadset"),
        ("020000000001/200a", "ffffffffffff/200a"),
        ("/200a", "/ffff"),
        ("020000000001", "000000000000"),
        ("USB\\VID_1234", "USB\\VID_а234"),
        (
            "00000000000000000000000000000001",
            "00000000000000000000000000000000",
        ),
    ] {
        assert_ne!(s.replace(from, to), s);
        assert!(
            Profile::parse(&s.replace(from, to)).is_err(),
            "{from} -> {to}"
        );
    }
}
#[test]
fn allow_list_is_unique_and_small() {
    let mut s = plan().pack();
    assert!(Profile::parse(&(s.clone() + "headset=020000000001/200a\n")).is_err());
    for i in 2..=8 {
        s += &format!("headset=02000000000{i}/200a\n")
    }
    assert_eq!(Profile::parse(&s).unwrap().allowed().unwrap().len(), 8);
    assert!(Profile::parse(&(s + "headset=020000000009/200a\n")).is_err());
}
#[test]
fn journal_rejects_every_truncation_and_every_single_bit_change() {
    let rec = record();
    let mut b = rec.pack();
    assert!(!String::from_utf8_lossy(&b).contains("S-1-5-21"));
    assert!(!String::from_utf8_lossy(&b).contains("020000000001/200a"));
    assert_eq!(Record::parse(&b).unwrap(), rec);
    for i in 0..b.len() {
        assert!(Record::parse(&b[..i]).is_err());
        for bit in 0..8 {
            b[i] ^= 1 << bit;
            assert!(Record::parse(&b).is_err(), "{i} {bit}");
            b[i] ^= 1 << bit;
        }
    }
}
#[test]
fn worker_identity_and_endpoint_are_not_wildcards() {
    let mut r = record();
    r.worker.pid = 4;
    assert!(Record::parse(&r.pack()).is_err());
    r.worker.pid = 16;
    r.worker.created = 0;
    assert!(Record::parse(&r.pack()).is_err());
    assert!(Ticket::check(1023, &r.ticket.bus).is_err());
    for s in [
        "",
        "t",
        "T00000000000000000000000000000",
        "T00000000000000000000000000000G",
        "T123456789abcdef123456789ABCDEF",
    ] {
        assert!(Ticket::check(4096, s).is_err());
    }
}
#[test]
fn versions_compare_all_four_components() {
    assert_eq!(identity::version("65535.65535.65535.65535"), Ok(u64::MAX));
    for bad in [
        "10.0.2",
        "10.0.2.0.1",
        "1.2.3.65536",
        "0.0.0.0",
        "1.2.+3.4",
        "10.0..2",
        "1.2.3.4 ",
    ] {
        assert!(identity::version(bad).is_err())
    }
}
#[test]
fn physical_identity_includes_parent_package_and_started_class() {
    use DriverState::*;
    let t = plan().target;
    let mut snapshot = Snapshot {
        instance: &t.instance,
        parent: &t.parent,
        container: t.container,
        driver: Some(&t.original),
        unconfigured: false,
        class: identity::BLUETOOTH,
        started: true,
    };
    assert_eq!(snapshot.classify(&t), Original);
    for n in 0..7 {
        let mut foreign = t.clone();
        match n {
            0 => foreign.instance.push('2'),
            1 => foreign.container += 1,
            2 => foreign.parent.push('Z'),
            3 => foreign.original.inf.push('Z'),
            4 => foreign.original.service.push('Z'),
            5 => foreign.original.section.push('Z'),
            _ => foreign.original.version += 1,
        }
        assert_eq!(snapshot.classify(&foreign), Foreign)
    }
    snapshot.started = false;
    assert_eq!(snapshot.classify(&t), Transition);
    snapshot.class = identity::USB_DEVICE;
    assert_eq!(snapshot.classify(&t), Foreign);
    snapshot.driver = Some(&t.bridge);
    assert_eq!(snapshot.classify(&t), StoppedBridge);
    snapshot.started = true;
    assert_eq!(snapshot.classify(&t), Bridge);
}
#[test]
fn virtual_startup_requires_separate_port_and_healthy_bluetooth() {
    let t = plan().target;
    let test = |p, id, loc: &str, class, service, ok| {
        let v = os::wide(&format!("{loc}\0"));
        identity::virtual_match(&t, p, id, &v, class, service, ok)
    };
    let v = r"USB\VID_1234&PID_7001\CHILD";
    let loc = "ROOT(0)#USBROOT(0)#USB(7)";
    assert!(test(7, v, loc, true, "BTHUSB", true));
    assert!(!test(7, &t.instance, loc, true, "BTHUSB", true));
    assert!(!test(8, v, loc, true, "BTHUSB", true));
    assert!(!test(7, v, loc, true, "winusb", true));
    assert!(!test(7, v, loc, true, "BTHUSB", false));
    assert!(!test(7, v, loc, false, "BTHUSB", true));
    assert!(!test(
        7,
        r"USB\VID_1234&PID_7002\CHILD",
        loc,
        true,
        "BTHUSB",
        true
    ));
}
#[test]
fn interface_must_be_local_unique_and_double_terminated() {
    let p = os::wide(r"\\?\USB#VID_1234#LAB");
    assert!(identity::unique_path(&p).is_err());
    let mut paths = p.clone();
    paths.push(0);
    let first = identity::unique_path(&paths).unwrap();
    assert!(identity::matches_interface(
        first,
        &os::wide(r"\\?\usb#vid_1234#lab")
    ));
    paths.extend_from_slice(&p);
    assert!(identity::unique_path(&paths).is_err());
    assert!(identity::unique_path(&[0, 0]).is_err());
}
#[test]
fn kernel_peer_pins_host_ports_and_pid_in_network_order() {
    let tuple = [0x0100007f, 0x3412, 0x0100007f, 0x7856, 4];
    assert!(identity::pair_owner(tuple, 0x1234, 0x5678));
    for n in 0..5 {
        let mut t = tuple;
        t[n] += 1;
        assert!(!identity::pair_owner(t, 0x1234, 0x5678))
    }
    assert!(!identity::pair_owner(tuple, 0x5678, 0x1234));
}
#[test]
fn windows_restart_policy_rejects_loops_commands_reboot_and_missing_recovery() {
    let ok = [(1, 3000), (1, 10000), (0, 0)];
    assert!(recovery_policy(true, false, &ok));
    assert!(!recovery_policy(false, false, &ok));
    assert!(!recovery_policy(true, true, &ok));
    for bad in [
        &[][..],
        &[(1, 2000)],
        &[(1, 0), (0, 0)],
        &[(1, 61000), (0, 0)],
        &[(2, 2500), (0, 0)],
        &[(3, 2500), (0, 0)],
        &[(1, 3000), (1, 3000)],
    ] {
        assert!(!recovery_policy(true, false, bad))
    }
}
#[test]
fn power_notices_coalesce_without_rearming_after_shutdown() {
    let c = Intent::new();
    assert!(!c.notify(Notice::Resume));
    for i in 1..=64 {
        assert!(c.notify(Notice::Suspend));
        assert!(!c.notify(Notice::Suspend));
        assert!(c.notify(Notice::Resume));
        assert_eq!(c.state(), State::Ready(i));
    }
    c.notify(Notice::Suspend);
    assert!(c.notify(Notice::Stop));
    assert!(!c.notify(Notice::Resume));
    assert_eq!(c.state(), State::Exit);
}

// Compile the entire synthetic surface in the test harness. Commands are
// exercised only by the separately audited child-process runner.
const _: fn(bool) -> Result<()> = super::suite;
const _: fn() -> Result<()> = super::restart::before_loss;
const _: fn() -> Result<()> = super::endurance;
const _: fn() -> Result<()> = crate::pump::child;
mod controller_tests;
mod return_tests;
