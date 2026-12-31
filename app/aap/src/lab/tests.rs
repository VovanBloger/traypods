use super::*;
use crate::{
    guard::{Outcome, Stop, Supervisor},
    ipc::IpcError,
    order::{Client, Menu, Pair},
    voice::{BUSY, INTERRUPTED, UNSUPPORTED},
};
use frames::{alt, field, read, unlink, voice};

fn session() -> call::Rig {
    let mut s = Session::new(Radio::new(), 0);
    attach(&mut s, 0).unwrap();
    s
}
fn status(p: &[u8]) -> i32 {
    field(p, 20) as i32
}

#[test]
fn all_two_part_wire_splits_and_bytewise_stream() {
    let raw = [
        import(),
        alt(1, 2),
        voice(2, true, 0),
        voice(3, false, 0),
        read(4, 1),
        unlink(5, 4),
    ]
    .concat();
    for n in 0..=raw.len() + 1 {
        let mut s = Session::new(Radio::new(), 0);
        let mut r = Vec::new();
        if n <= raw.len() {
            r.extend(s.step(&raw[..n], 1).unwrap());
            r.extend(s.step(&raw[n..], 2).unwrap());
        } else {
            for (t, b) in raw.chunks(1).enumerate() {
                r.extend(s.step(b, t as u64).unwrap());
            }
        }
        assert_eq!(r.len(), 5);
        assert_eq!(r.remove(0).len(), 320);
        r.sort_by_key(|p| field(p, 4));
        assert!(r[..3].iter().all(|p| frames::valid(p)));
        assert_eq!(r[1].len(), 147);
        assert_eq!(r[2].len(), 96);
        assert_eq!(
            (field(&r[3], 0), field(&r[3], 4), status(&r[3])),
            (4, 5, INTERRUPTED)
        );
        assert_eq!(s.deadline(), None);
        assert_eq!(s.attached().unwrap().pending_count(), 0);
    }
}
#[test]
fn negotiation_bus_and_partial_deadlines_close_the_session() {
    let mut s = Session::new(Radio::new(), 0);
    assert_eq!(s.deadline(), Some(5000));
    assert!(s.step(&import()[..39], 4999).unwrap().is_empty());
    assert!(s.step(&[0], 5000).is_err());
    assert_eq!(s.state(), State::Closed);
    let mut bad = import();
    bad[8] = b'2';
    let mut s = Session::new(Radio::new(), 0);
    let r = s.step(&bad, 1).unwrap();
    assert_eq!(r[0].len(), 8);
    assert_ne!(field(&r[0], 4), 0);
    assert_eq!(s.state(), State::Closed);
    let mut s = session();
    assert_eq!(s.deadline(), None);
    s.step(&read(1, 1)[..10], 40).unwrap();
    assert_eq!(s.deadline(), Some(2040));
    s.step(&[0], 2039).unwrap();
    assert!(s.step(&[], 2040).is_err());
    assert!(s.attached().is_none());
    assert!(s.step(&import(), 3000).is_err());
}
#[test]
fn duplicate_sequences_bogus_devid_and_nonmonotonic_time_fail_closed() {
    for mut packet in [read(4, 2), read(5, 1), voice(6, true, 0)] {
        let mut s = session();
        s.step(&read(4, 1), 10).unwrap();
        if field(&packet, 4) == 5 {
            packet[9] ^= 4;
        }
        let t = if field(&packet, 4) == 6 { 9 } else { 11 };
        assert!(s.step(&packet, t).is_err());
        assert_eq!(s.state(), State::Closed);
        assert_eq!(s.deadline(), None);
    }
}
#[test]
fn queue_limits_unlink_and_reuse_do_not_complete_the_same_id_twice() {
    let mut s = session();
    let many: Vec<_> = (0..65).flat_map(|n| read(n, 1)).collect();
    let v = s.step(&many, 0).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(status(&v[0]), BUSY);
    assert_eq!(s.attached().unwrap().pending_count(), 64);
    for (n, want) in [(70, INTERRUPTED), (71, 0)] {
        let r = s.step(&unlink(n, 0), 1).unwrap();
        assert_eq!(status(&r[0]), want);
    }
    assert!(s.step(&read(0, 1), 2).unwrap().is_empty());
    let mut s = session();
    s.step(&alt(1, 2), 0).unwrap();
    let v = s
        .step(
            &[voice(2, true, 0), unlink(3, 2), voice(2, true, 1)].concat(),
            2,
        )
        .unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(status(&v[0]), INTERRUPTED);
    assert_eq!(field(&v[1], 4), 2);
    assert!(frames::valid(&v[1]));
    assert_eq!(v[1][51], pattern(54, 0xd3));
    assert!(s.step(&[], 501).unwrap().is_empty());
    assert_eq!(s.deadline(), None);
}
#[test]
fn reject_unavailable_alt_but_disconnect_on_failed_stop() {
    let mut s = session();
    s.step(&alt(1, 2), 0).unwrap();
    let r = s.step(&alt(2, 99), 1).unwrap();
    assert_eq!(status(&r[0]), UNSUPPORTED);
    assert_eq!(s.attached().unwrap().transport.alt, 0);
    s.step(&alt(3, 3), 2).unwrap();
    s.attached().unwrap().transport.fail_stop = true;
    assert!(s.step(&alt(4, 2), 3).is_err());
    assert_eq!(s.state(), State::Closed);
}
#[test]
fn no_command_during_call_or_after_button_change() {
    for live_call in [false, true] {
        let mut s = call::prepared().unwrap();
        let (mut max, _) = call::pair(&mut s).unwrap();
        if live_call {
            s.step(&alt(501, 2), 26).unwrap();
        } else {
            s.attached().unwrap().transport.button(MAX, 1);
            s.step(&[], 26).unwrap();
        }
        let q = max.client.request(Some(Mode::Cancel)).unwrap();
        let why = max.menu.call(s.attached().unwrap(), 27, &q).unwrap_err();
        assert_eq!(
            why,
            if live_call {
                IpcError::Busy
            } else {
                IpcError::Rejected
            }
        );
        assert_eq!(s.attached().unwrap().transport.peers[0].commands, 0);
        assert_eq!(max.client.confirmed(), None);
    }
}
#[test]
fn reconnect_same_handle_or_entire_usb_session_invalidates_old_menu() {
    for entire in [true, false] {
        let mut s = call::prepared().unwrap();
        let (mut old, _) = call::pair(&mut s).unwrap();
        if entire {
            s.close().unwrap();
            s = call::prepared().unwrap();
            call::pair(&mut s).unwrap();
        } else {
            let r = &mut s.attached().unwrap().transport;
            r.events.push_back(vec![5, 4, 0, MAX as u8, 0, 19]);
            r.connect(MAX);
            for t in 26..41 {
                s.step(&[], t).unwrap();
            }
        }
        assert_eq!(
            s.attached().unwrap().snapshot(ADDR, 0x200a).mode,
            Some(Mode::Transparent)
        );
        assert!(old.exchange(&mut s, 42, Some(Mode::Cancel)).is_err());
        assert_eq!(s.attached().unwrap().transport.peers[0].commands, 0);
    }
}
#[test]
fn no_late_success_after_timed_out_change_even_if_the_button_now_matches() {
    let mut s = call::prepared().unwrap();
    let (mut first, _) = call::pair(&mut s).unwrap();
    s.attached().unwrap().transport.drop_ack = true;
    assert_eq!(
        first.exchange(&mut s, 26, Some(Mode::Cancel)).unwrap(),
        None
    );
    s.step(&[], 27).unwrap();
    assert_eq!(first.exchange(&mut s, 3025, None).unwrap(), None);
    assert_eq!(s.deadline(), Some(3026));
    s.step(&[], 3026).unwrap();
    assert_eq!(s.attached().unwrap().snapshot(ADDR, 0x200a).mode, None);
    s.attached().unwrap().transport.button(MAX, 2);
    s.step(&[], 3027).unwrap();
    assert!(first.exchange(&mut s, 3028, None).is_err());
    assert_eq!(first.client.confirmed(), None);
    let mut new = call::Window::new(MAX, 3029);
    assert_eq!(
        new.exchange(&mut s, 3029, None).unwrap(),
        Some(Mode::Cancel)
    );
}
#[test]
fn pin_pair_serial_and_reply_identity_before_exposing_state() {
    let mut s = call::prepared().unwrap();
    call::pair(&mut s).unwrap();
    let pair = Pair::new(ADDR, 0x200a).unwrap();
    let mut c = Client::new(pair);
    let q = c.request(None).unwrap();
    assert_eq!(c.request(None), Err(IpcError::Busy));
    for pos in [0, 3, 4, 8, 16, 24, 27, 28, 34] {
        let mut corrupted = q.clone();
        corrupted[pos] ^= 1;
        let mut m = Menu::open(pair, 26);
        assert!(m.call(s.attached().unwrap(), 26, &corrupted).is_err());
        assert!(m.call(s.attached().unwrap(), 26, &q).is_err());
    }
    let mut m = Menu::open(pair, 26);
    let reply = m.call(s.attached().unwrap(), 26, &q).unwrap();
    assert!(m.call(s.attached().unwrap(), 26, &q).is_err());
    for pos in [0, 3, 4, 24, 27, 28, 34] {
        let mut corrupted = reply.clone();
        corrupted[pos] ^= 1;
        assert!(c.reply(&corrupted).is_err());
    }
    assert_eq!(c.reply(&reply).unwrap(), Some(Mode::Transparent));
    assert!(c.reply(&reply).is_err());
    assert!(c.request(Some(Mode::Adaptive)).is_err());
    assert!(c.request(Some(Mode::Transparent)).is_err());
}
#[test]
fn stop_always_attempts_handback_after_a_failed_drain() {
    let mut h = Machine::new();
    let mut w = Supervisor::default();
    let l = w.start(&mut h, device(), id(2), 0).unwrap();
    let mut s = session();
    s.attached().unwrap().transport.fail_drain = true;
    assert_eq!(w.stop(&mut h, l, &mut s, Stop::Lost), Err(Fault::Drain));
    assert_eq!(h.current, Binding::Original);
    assert_eq!(h.record, None);
    assert_eq!(w.check(&mut h, 20, false), Ok(Outcome::Clean));
}
#[test]
fn old_retry_cannot_trigger_early_handback_of_a_successor() {
    let mut h = Machine::new();
    let mut w = Supervisor::default();
    let old = w.start(&mut h, device(), id(88), 0).unwrap();
    h.fail_restore = true;
    assert_eq!(w.check(&mut h, 3001, false), Err(Fault::Verify));
    let mut other = Supervisor::default();
    h.fail_restore = false;
    assert_eq!(other.check(&mut h, 3002, true), Ok(Outcome::Restored));
    let new = other.start(&mut h, device(), id(89), 3003).unwrap();
    assert_eq!(w.check(&mut h, 3300, false), Ok(Outcome::Watching));
    assert_eq!(h.current, Binding::Owned(new.generation));
    assert_eq!(
        w.heartbeat(&mut h, &mut old.clone(), 3400),
        Err(Fault::Stale)
    );
}

#[test]
fn long_mixed_signaling_is_returned_in_controller_sized_fragments() {
    let mut s = call::prepared().unwrap();
    call::pair(&mut s).unwrap();
    let r = &mut s.attached().unwrap().transport;
    r.events
        .push_back(vec![14, 11, 1, 5, 16, 0, 27, 0, 0, 8, 0, 0, 0]);
    let mut echo = vec![8, 9, 48, 0];
    echo.extend(0u8..48);
    let mut both = echo.clone();
    let [lo, hi] = r.peers[0].cid.to_le_bytes();
    both.extend([4, 39, 4, 0, lo, hi, 0, 0]);
    let first = acl(MAX, 1, &both);
    for (i, payload) in first[4..].chunks(27).enumerate() {
        let mut b = vec![
            MAX as u8,
            if i == 0 { 0x20 } else { 0x10 },
            payload.len() as u8,
            0,
        ];
        b.extend(payload);
        r.inbound.push_back(b);
    }
    let req: Vec<_> = (1..=3).flat_map(|n| read(n, 2)).collect();
    let v = s.step(&req, 26).unwrap();
    assert_eq!(v.len(), 3);
    let mut full = Vec::new();
    for (i, p) in v.iter().enumerate() {
        assert!(p.len() <= 48 + 4 + 27);
        assert_eq!(p[49], if i == 0 { 0x20 } else { 0x10 });
        full.extend_from_slice(&p[52..]);
    }
    assert_eq!(full, &acl(MAX, 1, &echo)[4..]);
}

#[test]
fn deferred_choice_is_cancelled_on_exit_call_or_physical_change() {
    for event in 0..3 {
        let mut s = call::prepared().unwrap();
        let (mut max, _) = call::pair(&mut s).unwrap();
        // Temporarily take away the single private controller credit.
        s.attached().unwrap().mux.require_capacity();
        assert_eq!(max.exchange(&mut s, 26, Some(Mode::Cancel)).unwrap(), None);
        match event {
            0 => drop(max),
            1 => {
                s.step(&alt(501, 2), 27).unwrap();
                assert!(max.exchange(&mut s, 27, None).is_err());
            }
            _ => {
                s.attached().unwrap().transport.button(MAX, 2);
                s.step(&[], 27).unwrap();
                assert!(max.exchange(&mut s, 27, None).is_err());
            }
        }
        s.attached()
            .unwrap()
            .transport
            .events
            .push_back(vec![14, 11, 1, 5, 16, 0, 0xfd, 3, 0, 8, 0, 0, 0]);
        s.step(&[], 28).unwrap();
        assert_eq!(s.attached().unwrap().transport.peers[0].commands, 0);
        assert_eq!(s.deadline(), None);
    }
}
#[test]
fn a_write_receipt_can_never_stand_in_for_a_new_headset_report() {
    let mut s = call::prepared().unwrap();
    let (mut a, _) = call::pair(&mut s).unwrap();
    let set = a.client.request(Some(Mode::Cancel)).unwrap();
    let mut receipt = a.menu.call(s.attached().unwrap(), 26, &set).unwrap();
    receipt[16] += 1;
    receipt[24 + 13] = 2;
    assert!(a.client.reply(&receipt).is_err());
    assert_eq!(a.client.confirmed(), None);
}

#[test]
fn after_a_scheduler_pause_drain_every_already_completed_request_in_the_batch() {
    // A late wake can expose a backlog in a single USB/IP read. All fake
    // transfers complete immediately. No genuine pending I/O is discarded.
    for count in [20, 1, 2, 4, 8, 9, 12, 16, 17, 24, 30, 34] {
        let mut s = call::prepared().unwrap();
        call::choose(&mut s).unwrap();
        s.step(&alt(800, 2), 40).unwrap();
        let data: Vec<u8> = (0..count).flat_map(|i| frames::batch(i, true)).collect();
        let mut replies = s.step(&data, 40 + 3 * count as u64).unwrap();
        replies.sort_by_key(|p| field(p, 4));
        assert_eq!(replies.len(), count * 14, "backlog {count}");
        for (i, group) in replies.chunks(14).enumerate() {
            assert_eq!(
                frames::verify(group, i, true),
                Ok(14),
                "count {count} frame {i}"
            );
        }
        let p = s.attached().unwrap();
        assert_eq!(
            (p.transport.sent, p.transport.received),
            (count * 51, count * 51)
        );
        assert_eq!(p.pending_count(), 0);
    }
}

#[test]
fn large_voice_only_burst_reaps_ready_buffers_and_keeps_true_backpressure() {
    for lost in [false, true] {
        let mut s = session();
        s.step(&alt(1, 2), 1).unwrap();
        s.attached().unwrap().transport.drop_transfer = lost;
        let req: Vec<_> = (0..96u32)
            .flat_map(|i| voice(i + 2, true, i as usize))
            .collect();
        let replies = s.step(&req, 2).unwrap();
        if lost {
            assert_eq!(replies.len(), 88);
            assert!(replies.iter().all(|r| status(r) == BUSY));
            let timeouts = s.step(&[], 502).unwrap();
            assert_eq!(timeouts.len(), 8);
            assert!(timeouts.iter().all(|r| status(r) == -110));
        } else {
            assert_eq!(replies.len(), 96);
            assert!(replies
                .iter()
                .all(|r| frames::valid(r) && field(r, 24) == 51));
        }
        assert_eq!(s.attached().unwrap().pending_count(), 0);
    }
}

#[test]
fn do_not_even_start_a_new_accessory_handshake_mid_call() {
    let mut s = call::prepared().unwrap();
    s.step(&alt(1, 2), 2).unwrap();
    let mut max = call::Window::new(MAX, 3);
    assert!(max.exchange(&mut s, 3, None).is_err());
    assert_eq!(s.attached().unwrap().transport.private_writes, 0);
    assert_eq!(frames::step(&mut s, 4, 0, true), Ok(14));
}

#[test]
fn transport_write_failure_revokes_every_client_and_permits_handback() {
    for during_command in [false, true] {
        let mut s = call::prepared().unwrap();
        let p = Pair::new(ADDR, 0x200a).unwrap();
        let mut c = Client::new(p);
        let first = c.request(None).unwrap();
        if during_command {
            call::pair(&mut s).unwrap();
            let (id, data) = s.open_menu(&[p], 26, &first).unwrap();
            c.reply(&data).unwrap();
            s.attached().unwrap().transport.fail_write = true;
            let q = c.request(Some(Mode::Cancel)).unwrap();
            assert_eq!(s.menu_message(id, 27, &q), Err(IpcError::NotReady));
        } else {
            s.attached().unwrap().transport.fail_write = true;
            assert_eq!(s.open_menu(&[p], 26, &first), Err(IpcError::NotReady));
        }
        assert_eq!(s.state(), State::Closed);
        assert_eq!(s.menu_count(), 0);
        assert_eq!(s.deadline(), None);
        assert!(c.confirmed().is_none());
        let mut h = Machine::new();
        let mut w = Supervisor::default();
        let l = w.start(&mut h, device(), id(1), 0).unwrap();
        assert_eq!(
            w.stop(&mut h, l, &mut s, Stop::WorkerFailure),
            Ok(Outcome::Restored)
        );
        assert_eq!(h.current, Binding::Original);
    }
}

#[test]
fn post_stall_stream_drains_through_partial_urbs_beyond_the_single_read_limit() {
    // A 283.479 ms late wake at 3 ms per tick queues about 95 ticks.
    // Include longer pauses and reads cut inside USB/IP headers and payloads.
    for (count, read_size) in [
        (95, usize::MAX),
        (95, 4093),
        (137, usize::MAX),
        (167, 65536),
        (334, usize::MAX),
    ] {
        let mut rig = call::prepared().unwrap();
        call::choose(&mut rig).unwrap();
        rig.step(&alt(800, 2), 40).unwrap();
        let data: Vec<u8> = (0..count).flat_map(|i| frames::batch(i, true)).collect();
        assert!(data.len() > MAX_COMMAND);
        let mut received = vec![];
        let mut n = 0;
        let mut windows = 0;
        let mut now = 40 + 3 * count as u64;
        for input in data.chunks(read_size) {
            rig.drain_input(
                input,
                || {
                    now += 1;
                    now
                },
                |replies| {
                    assert!(replies.len() < 256, "no unbounded output batch");
                    windows += 1;
                    n += replies.len();
                    received.extend_from_slice(replies);
                    Ok(())
                },
            )
            .unwrap();
        }
        assert!(windows > 1);
        assert_eq!(n, count * 14);
        received.sort_by_key(|p| field(p, 4));
        for (i, group) in received.as_chunks::<14>().0.iter().enumerate() {
            assert_eq!(frames::verify(group, i, true), Ok(14), "frame {i}");
        }
        let p = rig.attached().unwrap();
        assert_eq!(
            (p.transport.sent, p.transport.received),
            (count * 51, count * 51)
        );
        assert_eq!(p.pending_count(), 0);
        assert_eq!(p.transport.peers.iter().map(|p| p.commands).sum::<u32>(), 3);
    }
}

#[test]
fn stream_sink_failure_closes_in_place_and_cannot_replay_a_backlog() {
    let mut rig = call::prepared().unwrap();
    call::choose(&mut rig).unwrap();
    rig.step(&alt(800, 2), 40).unwrap();
    let data: Vec<u8> = (0..95).flat_map(|i| frames::batch(i, true)).collect();
    let mut calls = 0;
    let mut clocks = 0;
    let result = rig.drain_input(
        &data,
        || {
            clocks += 1;
            325 + clocks
        },
        |replies| {
            assert!(!replies.is_empty());
            calls += 1;
            if calls == 2 {
                Err("test sink disconnected")
            } else {
                Ok(())
            }
        },
    );
    assert_eq!(result, Err("test sink disconnected"));
    assert_eq!((calls, clocks), (2, 2));
    assert_eq!(rig.state(), State::Closed);
    assert!(rig
        .drain_input(&data, || 328, |_| panic!("replayed stale data"))
        .is_err());
    assert!(rig.close().is_ok());
}

#[test]
fn stream_empty_tick_reaps_one_expired_transfer_without_replaying_audio() {
    let mut s = session();
    s.step(&alt(1, 2), 1).unwrap();
    s.attached().unwrap().transport.drop_transfer = true;
    s.drain_input(&voice(77, true, 0), || 10, |_| panic!("premature reply"))
        .unwrap();
    assert_eq!(s.deadline(), Some(510));
    s.drain_input(&[], || 509, |_| panic!("early timeout"))
        .unwrap();
    let mut replies = 0;
    s.drain_input(
        &[],
        || 510,
        |batch| {
            assert_eq!(batch.len(), 1);
            assert_eq!(field(&batch[0], 4), 77);
            assert_eq!(status(&batch[0]), -110);
            assert_eq!(field(&batch[0], 24), 0);
            replies += 1;
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(replies, 1);
    s.drain_input(&[], || 511, |_| panic!("duplicate timeout"))
        .unwrap();
    assert_eq!(s.attached().unwrap().pending_count(), 0);
}
