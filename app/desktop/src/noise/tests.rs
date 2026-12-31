use super::windows::{is_interface, stereo_address};
use super::*;
fn device(n: u8) -> Device {
    Device {
        id: format!("{{0.0.0.00000000}}.{{cccccccc-aaaa-bbbb-dddd-{n:012}}}"),
        name: "AirPods Max".into(),
        apple: Some(0x200a),
        kind: Kind::Max,
        bluetooth: true,
        auxiliary: false,
        battery: None,
        active: true,
    }
}
#[test]
fn device_eligibility_is_not_based_on_friendly_name_or_signal() {
    for pid in [0x200a, 0x201f, 0x202d] {
        let mut dev = device(1);
        dev.apple = Some(pid);
        assert!(supports(&dev));
        dev.active = false;
        assert!(!supports(&dev));
        dev.active = true;
        dev.bluetooth = false;
        assert!(!supports(&dev));
        dev.bluetooth = true;
        dev.auxiliary = true;
        assert!(!supports(&dev))
    }
    for pid in [None, Some(0x200e), Some(0x2006), Some(0xffff)] {
        let mut dev = device(2);
        dev.apple = pid;
        assert!(!supports(&dev))
    }
    let mut dev = device(3);
    dev.kind = Kind::Tower;
    assert!(!supports(&dev));
}
#[test]
fn stereo_and_aap_must_be_the_same_model_and_bluetooth_address() {
    let stereo = r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}_VID&0001004C_PID&200A\7&458def&0&A1B2C3D4E5F6_C00000000";
    let control = r"\\?\bthenum#{74ec2172-0bad-4d01-8f77-997b2be0722a}_vid&0001004c_pid&200a#7&456fff&0&a1b2c3d4e5f6_c00000000#{9eec98bb-3c54-45d4-a843-7900c4635e08}";
    let addr = 0xa1b2c3d4e5f6;
    assert_eq!(stereo_address(stereo, 0x200a), Some(addr));
    assert_eq!(stereo_address(stereo, 0x201f), None);
    for wrong in [
        "A1B2",
        "000000000000",
        "FFFFFFFFFFFF",
        "+12345678901",
        "A1B2C3D4E5FX",
        "",
    ] {
        assert_eq!(
            stereo_address(&stereo.replace("A1B2C3D4E5F6", wrong), 0x200a),
            None
        )
    }
    assert!(is_interface(control, 0x200a, addr));
    assert!(!is_interface(control, 0x200a, addr + 1));
    assert!(!is_interface(control, 0x201f, addr));
    for (from, to) in [
        ("74ec", "0000"),
        ("9eec", "0000"),
        ("200a", "200b"),
        ("bthenum", "root"),
        ("c00000000", "c01"),
        ("a1b2", "a1b3"),
        ("456fff", "abc#xyz"),
        ("456fff", "xyz\\q"),
    ] {
        assert!(!is_interface(&control.replace(from, to), 0x200a, addr))
    }
}

#[test]
fn a_status_requires_the_entire_mode_notification() {
    let slot = Slot::default();
    let mut event = [4, 0, 4, 0, 9, 0, 13, 2, 0, 0, 0];
    for n in 0..event.len() {
        slot.report(&event[..n]);
        assert_eq!(slot.current(), None)
    }
    for value in 0..=255 {
        event[7] = value;
        slot.report(&event);
        assert_eq!(
            slot.current(),
            match value {
                1 => Some(Mode::Off),
                2 => Some(Mode::Cancel),
                3 => Some(Mode::Transparent),
                _ => None,
            }
        );
    }
    event[7] = 2;
    slot.report(&event);
    slot.report(&[4, 0, 4, 0, 9, 0, 12, 3, 0, 0, 0]);
    assert_eq!(slot.current(), Some(Mode::Cancel));
    event[9] = 1;
    slot.report(&event);
    assert_eq!(slot.current(), None);
    event[9] = 0;
    slot.report(&event);
    slot.report(&event[..8]);
    assert_eq!(slot.current(), None);
}

#[test]
fn one_card_cannot_receive_another_pairs_reports() {
    let stop = Stop::new(6000).unwrap();
    let slot = Arc::new(Slot::default());
    let first = Watch {
        stop: stop.clone(),
        slot: slot.clone(),
    };
    slot.report(&[4, 0, 4, 0, 9, 0, 13, 3, 0, 0, 0]);
    assert_eq!(first.current(), Some(Mode::Transparent));
    drop(first);
    assert!(stop.stopped());
    let second = Watch {
        stop: Stop::new(6000).unwrap(),
        slot: Arc::default(),
    };
    slot.report(&[4, 0, 4, 0, 9, 0, 13, 2, 0, 0, 0]);
    assert_eq!(second.current(), None);
    second.slot.report(&[4, 0, 4, 0, 9, 0, 13, 1, 0, 0, 0]);
    second.stop.cancel();
    assert_eq!(second.current(), None);
}

#[test]
fn profile_path_needs_one_unique_apple_match_and_a_terminated_list() {
    use super::windows::select_path;
    let suffix = "#{10F099BF-0838-413A-9ABE-0A772795BFD0}";
    let mac = 0x020000000001;
    let matched = format!(
        r"\\?\BTHENUM#{{74ec2172-0bad-4d01-8f77-997b2be0722a}}_vid&0001004c_pid&200a#7&456fff&0&020000000001_c00000000{suffix}"
    );
    let other = matched.replace("020000000001", "020000000002");
    let list = |a: &str| a.encode_utf16().collect::<Vec<_>>();
    let two = list(&format!("{other}\0{matched}\0\0"));
    assert_eq!(
        select_path(&two, 0x200a, mac, suffix),
        Some(list(&format!("{matched}\0")))
    );
    assert_eq!(
        select_path(&two, 0x200a, mac + 1, suffix),
        Some(list(&format!("{other}\0")))
    );
    assert!(select_path(&two, 0x201f, mac, suffix).is_none());
    assert!(select_path(&two, 0x200a, mac + 2, suffix).is_none());
    assert!(select_path(&two, 0x200a, mac, "#{9EEC98BB-3C54-45D4-A843-7900C4635E08}").is_none());
    for bad in [
        format!("{matched}\0{matched}\0\0"),
        format!("{matched}\0"),
        format!("{matched}\0\0{other}\0\0"),
        format!("\0{matched}\0\0"),
    ] {
        assert!(select_path(&list(&bad), 0x200a, mac, suffix).is_none());
    }
}
