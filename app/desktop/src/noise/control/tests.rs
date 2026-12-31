use super::*;
use std::{
    thread,
    time::{Duration, Instant},
};

pub(in crate::noise) fn max() -> Device {
    Device {
        name: "AirPods Max".into(),
        id: "{0.0.0.00000000}.{da751d99-d113-4931-98cc-6bac88f41bfd}".into(),
        bluetooth: true,
        active: true,
        apple: Some(0x200a),
        auxiliary: false,
        kind: Kind::Max,
        battery: None,
    }
}

#[test]
fn supported_models_are_connected_stereo_devices_only() {
    let mut dev = max();
    for pid in [
        0x200a, 0x201f, 0x202d, 0x200e, 0x2014, 0x2024, 0x2027, 0x201b,
    ] {
        dev.apple = Some(pid);
        dev.kind = if AirPods::from_pid(pid).unwrap().over_ear() {
            Kind::Max
        } else {
            Kind::Buds
        };
        let target = Target::new(&dev).unwrap();
        dev.name = "Имя поменяли".into();
        assert!(target.matches(&dev));
        dev.active = false;
        assert!(!target.matches(&dev));
        dev.active = true;
        dev.bluetooth = false;
        assert!(!target.matches(&dev));
        dev.bluetooth = true;
        dev.auxiliary = true;
        assert!(!target.matches(&dev));
        dev.auxiliary = false;
        dev.kind = Kind::Speaker;
        assert!(!target.matches(&dev));
        dev.kind = Kind::Max;
        if !AirPods::from_pid(pid).unwrap().over_ear() {
            assert!(Target::new(&dev).is_none());
        }
    }
    let mut dev = max();
    for pid in [
        None,
        Some(0x2019),
        Some(0x2006),
        Some(0x200f),
        Some(0x2030),
        Some(0xffff),
    ] {
        dev.apple = pid;
        assert!(Target::new(&dev).is_none());
        dev.kind = Kind::Buds;
        assert!(Target::new(&dev).is_none());
        dev.kind = Kind::Max;
    }
    assert!(Target::offered(&max()).is_none());
}

#[test]
fn codes_match_our_independent_profile_and_cannot_select_adaptive() {
    assert_eq!(ioctl(None), 0x22e000);
    for (m, code) in [
        (Mode::Off, 0x22e00c),
        (Mode::Cancel, 0x22e004),
        (Mode::Transparent, 0x22e008),
    ] {
        assert_eq!(ioctl(Some(m)), code);
        assert_eq!(
            profile_reply(&[b'R', b'A', 1, m as u8], Some(m)),
            Ok(Reading::Known(m))
        );
        for b in 0..=255 {
            assert_eq!(
                profile_reply(&[b'R', b'A', 1, b], Some(m)).is_ok(),
                b == m as u8
            );
        }
    }
    assert_eq!(profile_reply(b"RA\x01\x04", None), Ok(Reading::Adaptive));
    for msg in [
        b"".as_slice(),
        b"RA\x02\x01",
        b"RA\x01\x01\x00",
        b"RA\x01",
        b"RT\x01\x01",
    ] {
        assert_eq!(profile_reply(msg, None), Err(Failure::Invalid));
    }
}

#[test]
fn approval_is_single_use_and_requires_a_live_reading() {
    let s = Shared::new(8000).unwrap();
    assert!(!s.ask(Mode::Off));
    s.report(Reading::Adaptive);
    assert_eq!(s.current(), Some(Reading::Adaptive));
    assert!(s.ask(Mode::Transparent));
    assert!(!s.ask(Mode::Cancel));
    assert_eq!(s.requested(), Some(Mode::Transparent));
    s.stop.cancel();
    assert!(s.current().is_none());
    let s = Shared::new(100).unwrap();
    s.report(Reading::Known(Mode::Off));
    assert!(!s.ask(Mode::Cancel));
}

pub(super) fn until(cond: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(2);
    while !cond() {
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn stale_menu_wrong_device_and_dropped_read_do_not_submit() {
    let dev = max();
    let target = Target::new(&dev).unwrap();
    let prior = Job::simulated(&target, Reading::Adaptive, true).unwrap();
    let shared = prior.state.clone();
    until(|| prior.current().is_some());
    let mut other = dev.clone();
    other.id.push('1');
    assert!(!prior.start(&other, Mode::Cancel));
    let mut other = dev.clone();
    other.apple = Some(0x201f);
    assert!(!prior.start(&other, Mode::Cancel));
    drop(prior);
    assert!(shared.stop.stopped());
    assert!(shared.requested().is_none());
    let next = Job::simulated(&target, Reading::Known(Mode::Cancel), true).unwrap();
    until(|| next.current().is_some());
    shared.report(Reading::Known(Mode::Off));
    assert_eq!(next.current(), Some(Reading::Known(Mode::Cancel)));
    assert!(next.start(&dev, Mode::Transparent));
    until(|| next.done());
    assert_eq!(next.finish(), Some(Mode::Transparent));
}

#[test]
fn incorrect_or_missing_replies_are_never_success() {
    let dev = max();
    let target = Target::new(&dev).unwrap();
    for reply in [Ok(Mode::Cancel), Err(Failure::Gone), Err(Failure::NoReply)] {
        let job = Job::spawn(target.clone(), move |_, state| {
            state.report(Reading::Adaptive);
            state.waiting.sleep(4000);
            reply
        })
        .unwrap();
        until(|| job.current().is_some());
        assert!(job.start(&dev, Mode::Off));
        until(|| job.done());
        assert!(job.finish().is_none());
    }
}
