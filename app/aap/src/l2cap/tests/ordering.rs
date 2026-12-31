use super::*;
const ADDR: u64 = 0x0200_0000_0001;
const H: u16 = 11;
fn complete(h: u16, n: u16) -> Vec<u8> {
    let mut x = vec![0x13, 5, 1];
    x.extend_from_slice(&h.to_le_bytes());
    x.extend_from_slice(&n.to_le_bytes());
    x
}
fn ready(handle: u16, addr: u64) -> HciL2capMux {
    let mut m = HciL2capMux::new();
    m.register_target(addr, 0x200a);
    m.on_hci_event(&hci_conn_complete(handle, addr));
    m.on_hci_event(&hci_encrypt(handle));
    m.drain_tx();
    m.on_hci_event(&complete(handle, 1));
    let link = m.links.get_mut(&handle).unwrap();
    link.l2cap_state = ChannelState::Open;
    link.remote_cid = 0x44;
    link.aap.subscribed = true;
    link.aap.mode = Some(Mode::Off);
    m
}
#[test]
fn every_order_of_host_and_accessory_credits_stays_on_the_correct_link() {
    let host = build_single_acl(H, 68, &[1; 25]);
    for mask in 0..256usize {
        let mut m = ready(H, ADDR);
        for n in 0..8 {
            if mask & (1 << n) != 0 {
                m.queue_l2cap_sdu(H, 69, &[0x33]);
                assert_eq!(m.drain_tx().len(), 1);
            } else {
                m.on_windows_acl_tx(&host);
            }
        }
        let completed = complete(H, 1);
        for n in 0..8 {
            assert_eq!(
                m.on_hci_event(&completed),
                (mask & (1 << n) == 0).then(|| completed.clone())
            );
        }
        let link = &m.links[&H];
        assert_eq!(link.injected_pending, 0);
        assert_eq!(link.host_tail, 0);
    }
}
#[test]
fn commands_wait_for_the_last_fragment_and_a_late_close_discards_unsent_data() {
    let mut m = ready(H, ADDR);
    let pkt = build_single_acl(H, 0x45, &[1; 17]);
    let start = acl_rx(H, 2, &pkt[4..12]);
    let tail = acl_rx(H, 1, &pkt[12..]);
    m.on_windows_acl_tx(&start);
    m.set_mode(ADDR, Mode::Cancel).unwrap();
    assert!(m.drain_tx().is_empty());
    assert_eq!(m.links[&H].injected_pending, 0);
    m.on_windows_acl_tx(&tail);
    assert_eq!(m.drain_tx().len(), 1);
    assert_eq!(m.on_hci_event(&complete(H, 2)), Some(complete(H, 2)));
    assert_eq!(m.on_hci_event(&complete(H, 1)), None);
    m.queue_l2cap_sdu(H, 0x44, &[1]);
    m.on_hci_event(&[5, 4, 0, 11, 0, 19]);
    m.on_hci_event(&hci_conn_complete(H, ADDR + 1));
    m.on_hci_event(&hci_encrypt(H));
    assert!(m.drain_tx().is_empty());
    assert_eq!(m.on_hci_event(&complete(H, 1)), Some(complete(H, 1)));
}
#[test]
fn controller_reservation_does_not_invent_a_slot_and_is_shared_by_both_airpods() {
    let mut m = HciL2capMux::new();
    m.require_capacity();
    for i in 0..2u16 {
        let h = H + i;
        let a = ADDR + u64::from(i);
        m.register_target(a, 0x200a);
        m.on_hci_event(&hci_conn_complete(h, a));
        m.on_hci_event(&hci_encrypt(h));
    }
    assert!(m.drain_tx().is_empty());
    let mut packet = [0x0e, 11, 1, 5, 16, 0, 0xfd, 3, 0, 1, 0, 0, 0];
    assert_eq!(m.on_hci_event(&packet).unwrap(), packet);
    assert!(m.drain_tx().is_empty());
    packet[9] = 8;
    assert_eq!(m.on_hci_event(&packet).unwrap()[9], 7);
    assert_eq!(m.drain_tx().len(), 1);
    assert!(m.drain_tx().is_empty());
    m.on_hci_event(&complete(H, 1));
    let tx = m.drain_tx();
    assert_eq!(tx.len(), 1);
    assert!(for_handle(&tx[0], H + 1));
}
#[test]
fn losing_encryption_or_reset_forgets_mode_and_drops_pending_traffic() {
    for event in [
        &[8, 4, 0, 11, 0, 0][..],
        &[8, 4, 5, 11, 0, 1],
        &[0x59, 5, 0, 11, 0, 0, 0],
        &[14, 4, 1, 3, 12, 0],
    ] {
        let mut m = ready(H, ADDR);
        m.set_mode(ADDR, Mode::Cancel).unwrap();
        m.on_hci_event(event);
        assert!(m.drain_tx().is_empty());
        assert!(m.set_mode(ADDR, Mode::Off).is_err());
        assert_eq!(m.link_by_addr(ADDR).and_then(|l| l.aap.mode), None);
    }
}
#[test]
fn matching_signal_id_alone_never_swallows_a_windows_channel() {
    let mut m = HciL2capMux::new();
    m.register_target(ADDR, 0x200a);
    m.on_hci_event(&hci_conn_complete(H, ADDR));
    m.on_hci_event(&hci_encrypt(H));
    let id = m.links[&H].conn_sig_id;
    let win = build_single_acl(
        H,
        CID_SIGNALING,
        &[3, id, 8, 0, 0x49, 0, 0x52, 0, 0, 0, 0, 0],
    );
    assert_eq!(m.on_controller_acl_rx(&win).unwrap(), win);
    assert_eq!(m.links[&H].l2cap_state, ChannelState::WaitConnRsp);
}
#[test]
fn expired_unsent_choice_is_not_flushed_after_resume() {
    let mut m = ready(H, ADDR);
    m.require_capacity();
    m.advance(23);
    m.set_mode(ADDR, Mode::Cancel).unwrap();
    assert!(m.set_mode(ADDR, Mode::Transparent).is_err());
    assert!(m.drain_tx().is_empty());
    m.advance(3024);
    m.capacity = Some(1);
    assert!(m.drain_tx().is_empty());
    assert!(m.links[&H].aap.pending_mode.is_none());
    assert!(m.links[&H].aap.mode.is_none());
}

#[test]
fn unanswered_signaling_does_not_block_the_next_menu() {
    let mut m = HciL2capMux::new();
    m.require_capacity();
    m.register_target(ADDR, 0x200a);
    m.on_hci_event(&hci_conn_complete(H, ADDR));
    m.on_hci_event(&hci_encrypt(H));
    let gen = m.links[&H].generation;
    assert_eq!(m.deadline(), Some(5000));
    m.advance(5000);
    assert!(m.tx_queue.is_empty());
    assert_eq!(m.deadline(), None);
    assert_ne!(m.links[&H].generation, gen);
    assert_eq!(m.links[&H].l2cap_state, ChannelState::Idle);
    m.register_target(ADDR, 0x200a);
    assert_eq!(m.deadline(), Some(10000));
}
#[test]
fn remote_channel_close_removes_waiting_change_but_sends_disconnect_reply() {
    let mut m = ready(H, ADDR);
    let cid = m.links[&H].local_cid.to_le_bytes();
    m.set_mode(ADDR, Mode::Cancel).unwrap();
    let req = build_single_acl(H, 1, &[6, 9, 4, 0, cid[0], cid[1], 0x44, 0]);
    assert_eq!(m.on_controller_acl_rx(&req), None);
    let tx = m.drain_tx();
    assert_eq!(tx.len(), 1);
    assert_eq!(&tx[0][8..], &[7, 9, 4, 0, cid[0], cid[1], 0x44, 0]);
    assert_eq!(m.links[&H].aap.mode, None);
}
#[test]
fn early_identical_report_cancels_an_unsent_choice() {
    let mut m = ready(H, ADDR);
    m.require_capacity();
    m.set_mode(ADDR, Mode::Cancel).unwrap();
    let note = build_single_acl(H, m.links[&H].local_cid, &Mode::Cancel.set_packet());
    assert_eq!(m.on_controller_acl_rx(&note), None);
    assert_eq!(m.links[&H].aap.pending_mode, None);
    assert!(!m.links[&H].mode_sent);
    m.capacity = Some(1);
    assert!(m.drain_tx().is_empty());
    assert_eq!(m.on_controller_acl_rx(&note), None);
    assert_eq!(m.links[&H].aap.pending_mode, None);
}
#[test]
fn unrelated_fragmented_signaling_is_forwarded_without_a_copy() {
    let mut m = HciL2capMux::new();
    m.on_hci_event(&hci_conn_complete(H, ADDR));
    for (flags, p) in [(2, vec![6, 0, 1, 0, 8, 5]), (1, vec![2, 0, 0, 1])] {
        let original = acl_rx(H, flags, &p);
        let ptr = original.as_ptr();
        let forwarded = m.route_owned(original).unwrap();
        assert_eq!(forwarded.as_ptr(), ptr);
    }
}
#[test]
fn private_report_requires_the_entire_sdu() {
    let mut m = ready(H, ADDR);
    let raw = build_single_acl(H, m.links[&H].local_cid, &Mode::Cancel.set_packet());
    for cut in 8..raw.len() {
        m.links.get_mut(&H).unwrap().aap.mode = Some(Mode::Off);
        assert_eq!(m.on_controller_acl_rx(&acl_rx(H, 2, &raw[4..cut])), None);
        assert_eq!(m.links[&H].aap.mode, Some(Mode::Off));
        assert_eq!(m.on_controller_acl_rx(&acl_rx(H, 1, &raw[cut..])), None);
        assert_eq!(m.links[&H].aap.mode, Some(Mode::Cancel));
    }
    let mut bad = raw;
    bad.push(0);
    let n = (bad.len() - 4) as u16;
    bad[2..4].copy_from_slice(&n.to_le_bytes());
    let revision = m.links[&H].mode_revision;
    assert_eq!(m.on_controller_acl_rx(&bad), None);
    assert_eq!(m.links[&H].mode_revision, revision);
}

#[test]
fn native_signaling_keeps_the_right_to_its_own_identifiers() {
    let mut m = HciL2capMux::new();
    m.on_hci_event(&hci_conn_complete(H, ADDR));
    m.on_hci_event(&hci_encrypt(H));
    let request = |id: u8| build_single_acl(H, 1, &[2, id, 4, 0, 0x19, 0, 0x44, 0]);
    m.on_windows_acl_tx(&request(0x90));
    m.register_target(ADDR, 0x200a);
    let ours = m.links[&H].conn_sig_id;
    assert_ne!(ours, 0x90);
    m.on_windows_acl_tx(&request(ours));
    let reject = build_single_acl(H, 1, &[1, ours, 2, 0, 0, 0]);
    assert_eq!(m.on_controller_acl_rx(&reject), Some(reject));
    assert_eq!(m.links[&H].l2cap_state, ChannelState::WaitConnRsp);
}

#[test]
fn when_windows_chooses_our_channel_ordinary_audio_has_priority() {
    let mut m = ready(H, ADDR);
    let cid = m.links[&H].local_cid;
    let [lo, hi] = cid.to_le_bytes();
    m.set_mode(ADDR, Mode::Cancel).unwrap();
    m.on_windows_acl_tx(&build_single_acl(H, 1, &[2, 17, 4, 0, 0x19, 0, lo, hi]));
    let win = build_single_acl(H, cid, &[8, 17, 2, 0, 11, 12]);
    assert_eq!(m.on_controller_acl_rx(&win), Some(win));
    assert!(m.drain_tx().is_empty());
    assert!(m.link_by_addr(ADDR).is_none());
    assert!(!m.open_aap_channel(H));
}
#[test]
fn two_live_handles_with_one_address_suspend_control_and_preserve_media() {
    let mut m = ready(H, ADDR);
    m.set_mode(ADDR, Mode::Cancel).unwrap();
    m.on_hci_event(&hci_conn_complete(H + 1, ADDR));
    m.on_hci_event(&hci_encrypt(H + 1));
    assert!(m.drain_tx().is_empty());
    assert!(m.link_by_addr(ADDR).is_none());
    assert!(m.set_mode(ADDR, Mode::Transparent).is_err());
    for h in H..=H + 1 {
        let media = build_single_acl(h, 0x44, &[5; 47]);
        assert_eq!(m.on_controller_acl_rx(&media), Some(media));
    }
}
#[test]
fn malformed_event_is_passed_through_without_mutating_credits() {
    let mut m = ready(H, ADDR);
    m.set_mode(ADDR, Mode::Cancel).unwrap();
    m.drain_tx();
    for pkt in [
        vec![19, 5, 2, H as u8, 0, 1, 0],
        vec![19, 5, 1, H as u8, 0, 1, 0, 9],
    ] {
        assert_eq!(m.on_hci_event(&pkt), Some(pkt));
        assert_eq!(m.links[&H].injected_pending, 1);
    }
    assert_eq!(m.on_hci_event(&complete(H, 1)), None);
}
