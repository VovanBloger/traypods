use super::*;
use crate::{
    lab::acl,
    voice::{FAILED, OVERFLOW},
};
fn open() -> WinUsbRadio {
    // All ABI calls in this module resolve to fake.rs. No OS handle.
    unsafe { WinUsbRadio::from_preopened(handle(1), 0x1234, 0x7001).unwrap() }
}
fn request(token: u64, input: bool, n: usize) -> Transfer {
    Transfer {
        token,
        input,
        lengths: vec![17; n],
        data: if input {
            vec![]
        } else {
            vec![token as u8; n * 17]
        },
    }
}
#[test]
fn device_identity_and_idle_state_before_any_alternate_change() {
    for case in 0..4 {
        fresh();
        state(|s| match case {
            0 => s.wrong_pipe = true,
            1 => s.speed = 0,
            2 => s.alt = 3,
            _ => (),
        });
        assert!(unsafe {
            WinUsbRadio::from_preopened(handle(1), 0x1234, if case == 3 { 7 } else { 0x7001 })
        }
        .is_err());
        if case == 2 {
            assert_eq!(state(|s| s.alt), 3);
        }
        check_released();
    }
}
#[test]
fn split_and_joined_usb_input_in_both_completion_modes() {
    for sync in [true, false] {
        fresh();
        let mut r = open();
        state(|s| {
            s.sync = sync;
            s.reads.extend([
                (0x81, vec![3]),
                (0x81, vec![3, 65, 66]),
                (0x81, vec![67, 1, 1, 99]),
            ]);
        });
        assert_eq!(r.poll_hci_event().unwrap(), Some(vec![3, 3, 65, 66, 67]));
        assert!(r.ready(Interest {
            event: true,
            acl: true
        }));
        assert_eq!(r.poll_hci_event().unwrap(), Some(vec![1, 1, 99]));
        let pkt = acl(31, 0x80, &[4; 195]);
        state(|s| s.reads.extend(pkt.chunks(64).map(|v| (0x82, v.to_vec()))));
        assert_eq!(r.poll_acl_in().unwrap(), Some(pkt.clone()));
        r.bulk_out_acl(&pkt).unwrap();
        assert_eq!(state(|s| s.writes.clone()), [pkt]);
        assert_eq!(
            r.wait_events(Interest {
                event: true,
                acl: true
            })
            .count(),
            2
        );
        drop(r);
        check_released();
        assert_eq!(state(|s| (s.cancelled, s.fences)), (2, 2));
    }
}
#[test]
fn both_directions_keep_count_without_a_winusb_byte_count() {
    fresh();
    let mut r = open();
    r.select_alt(2).unwrap();
    for i in 0..16 {
        r.start_voice(request(i, i % 2 == 0, 3)).unwrap();
    }
    assert_eq!(
        r.wait_events(Interest {
            event: true,
            acl: true
        })
        .count(),
        16
    );
    assert!(r.start_voice(request(17, true, 3)).is_err());
    assert!(r.select_alt(0).is_err());
    for i in 0..16 {
        let c = r.take_voice().unwrap().unwrap();
        assert_eq!(c.token, i);
        assert_eq!(c.status, 0);
        assert_eq!(c.packets.iter().map(|p| p.length).sum::<u32>(), 51);
        if i % 2 == 0 {
            assert_eq!(c.data, [vec![1; 17], vec![2; 17], vec![3; 17]].concat());
        } else {
            assert!(c.data.is_empty());
        }
    }
    state(|s| {
        assert_eq!(
            &s.continued[..4],
            &[(true, false), (false, false), (true, true), (false, true)]
        );
        for (i, bytes) in s.writes.iter().enumerate() {
            assert_eq!(*bytes, vec![i as u8 * 2 + 1; 51]);
        }
        assert_eq!(s.registered, 0);
    });
    drop(r);
    check_released();
    assert_eq!(state(|s| s.alt), 0);
}
#[test]
fn completion_errors_and_bad_in_offsets_never_fabricate_samples() {
    fresh();
    let mut r = open();
    r.select_alt(2).unwrap();
    state(|s| {
        s.partial_in = true;
        s.bad_offset = true;
        s.short = true;
    });
    r.start_voice(request(1, true, 3)).unwrap();
    r.start_voice(request(2, false, 3)).unwrap();
    let c = r.take_voice().unwrap().unwrap();
    assert_eq!(
        c.packets
            .iter()
            .map(|p| (p.length, p.status))
            .collect::<Vec<_>>(),
        [(16, 0), (0, FAILED), (0, OVERFLOW)]
    );
    assert_eq!(r.take_voice().unwrap().unwrap().status, FAILED);
    state(|s| s.fail_completion = true);
    r.start_voice(request(3, true, 3)).unwrap();
    assert_eq!(r.take_voice().unwrap().unwrap().status, FAILED);
    drop(r);
    check_released();
}
#[test]
fn cancellation_fences_and_no_buffer_reuse_after_failed_release() {
    fresh();
    let mut r = open();
    r.select_alt(2).unwrap();
    state(|s| s.idle = true);
    for i in 0..4 {
        r.start_voice(request(i, i % 2 == 0, 3)).unwrap();
    }
    assert!(r.take_voice().unwrap().is_none());
    r.cancel_voice(0).unwrap();
    assert_eq!(state(|s| s.registered), 3);
    state(|s| s.fail_release = true);
    assert!(r.cancel_voice(1).is_err());
    assert!(r.start_voice(request(4, true, 3)).is_err());
    assert!(r.quiesce().is_err());
    assert_eq!(state(|s| (s.fences, s.cancelled)), (4, 4));
    drop(r);
    check_released();
}
#[test]
fn deadlines_failed_submissions_and_short_writes() {
    fresh();
    let mut r = open();
    r.select_alt(2).unwrap();
    let packet = acl(14, 0x44, &[7; 12]);
    state(|s| s.reject = true);
    assert!(r.start_voice(request(4, true, 3)).is_err());
    assert_eq!(state(|s| s.registered), 0);
    state(|s| {
        s.reject = false;
        s.short = true;
    });
    assert!(r.bulk_out_acl(&packet).is_err());
    assert!(r.bulk_out_acl(&packet[1..]).is_err());
    state(|s| {
        s.short = false;
        s.idle = true;
    });
    assert!(r.bulk_out_acl(&packet).is_err());
    assert_eq!(state(|s| s.fences), 1);
    state(|s| s.idle = false);
    let test = [0x80, 6, 0, 1, 0, 0, 18, 0];
    assert_eq!(
        r.control_transfer(test, true, &[], 18).unwrap(),
        vec![0x19; 18]
    );
    assert!(r.control_transfer(test, true, &[], 17).is_err());
    assert!(r
        .control_transfer([0x40, 6, 0, 0, 0, 0, 0, 0], false, &[], 0)
        .is_err());
    drop(r);
    check_released();
}
#[test]
fn high_speed_frame_boundaries_and_no_unsafe_padding() {
    for (interval, min) in [(1, 8), (2, 4), (3, 2), (4, 1)] {
        fresh();
        state(|s| {
            s.speed = HighSpeed as u8;
            s.interval = interval;
        });
        let mut r = open();
        r.select_alt(2).unwrap();
        for n in 1..=16 {
            let success = r.start_voice(request(n as u64, true, n)).is_ok();
            assert_eq!(success, n % min == 0);
            if success {
                r.cancel_voice(n as u64).unwrap();
            }
        }
        let mut uneven = request(33, false, 8);
        uneven.lengths[5] = 15;
        assert!(r.start_voice(uneven).is_err());
        drop(r);
        check_released();
    }
}

#[test]
fn no_poll_of_a_signaled_input_while_the_corresponding_queue_is_full() {
    fresh();
    let mut r = open();
    let full = Interest {
        event: false,
        acl: false,
    };
    assert!(!r.ready(full));
    state(|s| s.sync = true);
    r.poll_acl_in().unwrap();
    r.poll_hci_event().unwrap();
    assert_eq!(r.wait_events(full).count(), 0);
    assert!(!r.ready(full));
    assert_eq!(
        r.wait_events(Interest {
            event: true,
            acl: false
        })
        .count(),
        1
    );
    r.select_alt(2).unwrap();
    r.start_voice(request(88, true, 3)).unwrap();
    assert!(r.ready(full));
    assert_eq!(r.wait_events(full).count(), 1);
    drop(r);
    check_released();
}
