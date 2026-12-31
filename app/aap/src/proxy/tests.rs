use crate::usbip::{UsbInterfaceDesc, USBIP_DIR_OUT, USB_SPEED_HIGH};
impl VoiceIo for FakeBluetoothController {}

use super::*;

#[test]
fn review_burst_is_ordered_and_backpressure_is_bounded() {
    let mut f = FakeBluetoothController::new(0x0200_0000_0001);
    let expected: Vec<_> = (0u16..257)
        .map(|i| f.acl_pkt(0x0041, &i.to_le_bytes()))
        .collect();
    f.acl_in.extend(expected.clone());
    let mut p = ProxyCore::new(f);
    for _ in 0..5 {
        assert!(p.pump_controller().unwrap().0.is_empty());
        assert_eq!(p.windows_rx.len(), 64);
        assert_eq!(p.transport.acl_in.len(), 257 - 64);
    }
    for (i, x) in expected.iter().enumerate() {
        assert!(p
            .handle_usbip_command(review_input(100 + i as u32))
            .unwrap()
            .is_empty());
        let (replies, _) = p.pump_controller().unwrap();
        assert_eq!(replies.len(), 1);
        assert_eq!(&replies[0][48..], x);
    }
    assert!(p.windows_rx.is_empty() && p.transport.acl_in.is_empty());
}

#[test]
fn review_a_short_read_fails_without_losing_the_complete_frame() {
    let mut f = FakeBluetoothController::new(0x0200_0000_0001);
    let first = f.acl_pkt(0x0041, &[17, 18, 19]);
    f.acl_in.push(first.clone());
    let mut p = ProxyCore::new(f);
    let UsbipCommand::Submit(mut sub) = review_input(50) else {
        unreachable!()
    };
    sub.transfer_buffer_length = 1;
    p.handle_usbip_command(UsbipCommand::Submit(sub)).unwrap();
    let (replies, _) = p.pump_controller().unwrap();
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].len(), 48);
    assert_ne!(
        i32::from_be_bytes(replies[0][20..24].try_into().unwrap()),
        0
    );
    p.handle_usbip_command(review_input(51)).unwrap();
    let (replies, _) = p.pump_controller().unwrap();
    assert_eq!(replies.len(), 1);
    assert_eq!(&replies[0][48..], &first);
    assert!(p.windows_rx.is_empty());
}

fn review_input(seq: u32) -> UsbipCommand {
    UsbipCommand::Submit(CmdSubmit {
        seqnum: seq,
        devid: 0x10001,
        direction: USBIP_DIR_IN,
        ep: EP_ACL,
        transfer_flags: 0,
        transfer_buffer_length: 1028,
        start_frame: 0,
        number_of_packets: 0,
        interval: 0,
        setup: [0; 8],
        payload: vec![],
        iso: vec![],
    })
}

#[test]
fn review_ordinary_data_survives_a_gap_in_windows_reads() {
    let mut f = FakeBluetoothController::new(0x0200_0000_0001);
    let first = f.acl_pkt(0x0041, &[17, 18, 19]);
    f.acl_in.push(first.clone());
    let mut p = ProxyCore::new(f);
    let (mut replies, _) = p.pump_controller().unwrap();
    replies.extend(p.handle_usbip_command(review_input(30)).unwrap());
    replies.extend(p.pump_controller().unwrap().0);
    let frames: Vec<_> = replies.iter().map(|r| &r[48..]).collect();
    assert_eq!(frames, vec![&first[..]]);
}
#[test]
fn review_two_frames_one_pending_read_second_delivered_later() {
    let mut f = FakeBluetoothController::new(0x0200_0000_0001);
    let first = f.acl_pkt(0x0041, &[1, 2, 3]);
    let second = f.acl_pkt(0x0042, &[4, 5, 6]);
    f.acl_in.extend([first.clone(), second.clone()]);
    let mut p = ProxyCore::new(f);
    let mut replies = p.handle_usbip_command(review_input(31)).unwrap();
    replies.extend(p.pump_controller().unwrap().0);
    replies.extend(p.handle_usbip_command(review_input(32)).unwrap());
    replies.extend(p.pump_controller().unwrap().0);
    let frames: Vec<_> = replies.iter().map(|r| &r[48..]).collect();
    assert_eq!(frames, vec![&first[..], &second[..]]);
}

#[test]
fn review_voice_out_is_transferred_or_explicitly_refused() {
    let mut p = ProxyCore::new(FakeBluetoothController::new(0x0200_0000_0001));
    let UsbipCommand::Submit(mut sub) = review_input(33) else {
        unreachable!()
    };
    sub.direction = USBIP_DIR_OUT;
    sub.ep = 3;
    sub.number_of_packets = 1;
    sub.interval = 1;
    sub.payload = vec![0; 48];
    sub.transfer_buffer_length = 48;
    sub.iso = vec![usbip::IsoPacketDesc {
        offset: 0,
        length: 48,
        actual_length: 0,
        status: 0,
    }];
    let result = p.handle_usbip_command(UsbipCommand::Submit(sub));
    if let Ok(replies) = result {
        assert_eq!(replies.len(), 1);
        let r = &replies[0];
        let status = i32::from_be_bytes(r[20..24].try_into().unwrap());
        let len = u32::from_be_bytes(r[24..28].try_into().unwrap());
        assert!(
            status != 0 || len == 48,
            "status={status} actual={len} of 48"
        );
    }
}

#[test]
fn review_inbound_one_read_has_integrity() {
    let mut f = FakeBluetoothController::new(0x0200_0000_0001);
    let first = f.acl_pkt(0x0041, &[17, 18, 19]);
    f.acl_in.push(first.clone());
    let mut p = ProxyCore::new(f);
    let mut replies = p.handle_usbip_command(review_input(40)).unwrap();
    replies.extend(p.pump_controller().unwrap().0);
    let frames: Vec<_> = replies.iter().map(|r| &r[48..]).collect();
    assert_eq!(frames, vec![&first[..]]);
}
use crate::protocol::{HELLO, PSM_AAP, SUBSCRIBE};
use crate::usbip::USBIP_CMD_SUBMIT;

struct FakeBluetoothController {
    bd_addr: u64,
    handle: u16,
    last_scid: u16,
    hci_events: Vec<Vec<u8>>,
    acl_in: Vec<Vec<u8>>,
    acl_out: Vec<Vec<u8>>,
    mode: Mode,
}

impl FakeBluetoothController {
    fn new(bd_addr: u64) -> Self {
        Self {
            bd_addr,
            handle: 0x000b,
            last_scid: 0,
            hci_events: Vec::new(),
            acl_in: Vec::new(),
            acl_out: Vec::new(),
            mode: Mode::Transparent,
        }
    }

    fn push_conn_and_encrypt(&mut self) {
        let mut cc = vec![0x03, 11, 0];
        cc.extend_from_slice(&self.handle.to_le_bytes());
        for i in 0..6 {
            cc.push(((self.bd_addr >> (i * 8)) & 0xff) as u8);
        }
        cc.push(0x01);
        cc.push(0x00);
        self.hci_events.push(cc);

        let mut enc = vec![0x08, 4, 0];
        enc.extend_from_slice(&self.handle.to_le_bytes());
        enc.push(0x01);
        self.hci_events.push(enc);
    }

    fn acl_pkt(&self, cid: u16, sdu: &[u8]) -> Vec<u8> {
        let hdr = (self.handle & 0x0fff) | (0b10 << 12);
        let total = 4 + sdu.len();
        let mut out = Vec::with_capacity(4 + total);
        out.extend_from_slice(&hdr.to_le_bytes());
        out.extend_from_slice(&(total as u16).to_le_bytes());
        out.extend_from_slice(&(sdu.len() as u16).to_le_bytes());
        out.extend_from_slice(&cid.to_le_bytes());
        out.extend_from_slice(sdu);
        out
    }
}

impl UsbHciTransport for FakeBluetoothController {
    fn descriptor(&self) -> UsbDeviceDesc {
        let mut d = UsbDeviceDesc {
            path: [0; 256],
            busid: [0; 32],
            busnum: 1,
            devnum: 1,
            speed: USB_SPEED_HIGH,
            id_vendor: 0x8087,
            id_product: 0x0033,
            bcd_device: 0,
            device_class: 0xe0,
            device_subclass: 0x01,
            device_protocol: 0x01,
            configuration_value: 1,
            num_configurations: 1,
            interfaces: vec![UsbInterfaceDesc {
                class: 0xe0,
                subclass: 0x01,
                protocol: 0x01,
            }],
        };
        d.set_busid("1-1");
        d
    }

    fn control_transfer(
        &mut self,
        _setup: [u8; 8],
        _dir_in: bool,
        _out_data: &[u8],
        _max_in: usize,
    ) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn bulk_out_acl(&mut self, data: &[u8]) -> Result<()> {
        self.acl_out.push(data.to_vec());
        let cid = u16::from_le_bytes([data[6], data[7]]);
        let sdu = &data[8..];
        if cid == 0x0001 && sdu.len() >= 4 {
            let code = sdu[0];
            let id = sdu[1];
            let body = &sdu[4..];
            if code == 0x02 && body.len() >= 4 {
                let psm = u16::from_le_bytes([body[0], body[1]]);
                let scid = u16::from_le_bytes([body[2], body[3]]);
                if psm == PSM_AAP {
                    self.last_scid = scid;
                    let mut rsp = vec![0x03, id, 8, 0];
                    rsp.extend_from_slice(&0x0055u16.to_le_bytes());
                    rsp.extend_from_slice(&scid.to_le_bytes());
                    rsp.extend_from_slice(&0u16.to_le_bytes());
                    rsp.extend_from_slice(&0u16.to_le_bytes());
                    self.acl_in.push(self.acl_pkt(0x0001, &rsp));

                    let mut cfg = vec![0x04, 0x21, 4, 0];
                    cfg.extend_from_slice(&scid.to_le_bytes());
                    cfg.extend_from_slice(&0u16.to_le_bytes());
                    self.acl_in.push(self.acl_pkt(0x0001, &cfg));
                }
            } else if code == 0x04 && body.len() >= 2 {
                let mut rsp = vec![0x05, id, 6, 0];
                rsp.extend_from_slice(&self.last_scid.to_le_bytes());
                rsp.extend_from_slice(&0u16.to_le_bytes());
                rsp.extend_from_slice(&0u16.to_le_bytes());
                self.acl_in.push(self.acl_pkt(0x0001, &rsp));
            }
        } else if cid == 0x0055 {
            if sdu == SUBSCRIBE {
                self.acl_in
                    .push(self.acl_pkt(self.last_scid, &self.mode.set_packet()));
            } else if let Some(crate::protocol::AapEvent::ListeningMode(m)) =
                crate::protocol::parse_packet(sdu)
            {
                self.mode = m;
                self.acl_in
                    .push(self.acl_pkt(self.last_scid, &m.set_packet()));
            }
        }
        Ok(())
    }

    fn poll_hci_event(&mut self) -> Result<Option<Vec<u8>>> {
        Ok((!self.hci_events.is_empty()).then(|| self.hci_events.remove(0)))
    }

    fn poll_acl_in(&mut self) -> Result<Option<Vec<u8>>> {
        Ok((!self.acl_in.is_empty()).then(|| self.acl_in.remove(0)))
    }
}

#[test]
fn end_to_end_usbip_proxy_tracks_and_switches_airpods_max_mode() {
    let addr = 0x0200_0000_0001;
    let mut fake = FakeBluetoothController::new(addr);
    fake.push_conn_and_encrypt();
    let mut proxy = ProxyCore::new(fake);

    // Windows submits pending IN URBs for HCI Events (EP 1) and ACL RX (EP 2).
    let mut evt_urb = vec![0u8; 48];
    evt_urb[0..4].copy_from_slice(&USBIP_CMD_SUBMIT.to_be_bytes());
    evt_urb[4..8].copy_from_slice(&1u32.to_be_bytes());
    evt_urb[8..12].copy_from_slice(&0x00010001u32.to_be_bytes());
    evt_urb[12..16].copy_from_slice(&USBIP_DIR_IN.to_be_bytes());
    evt_urb[16..20].copy_from_slice(&EP_HCI_EVT.to_be_bytes());
    evt_urb[24..28].copy_from_slice(&260u32.to_be_bytes());

    let (cmd1, _) = usbip::decode_command(&evt_urb).unwrap().unwrap();
    assert!(proxy.handle_usbip_command(cmd1).unwrap().is_empty());

    let mut evt_urb2 = evt_urb.clone();
    evt_urb2[4..8].copy_from_slice(&2u32.to_be_bytes());
    let (cmd2, _) = usbip::decode_command(&evt_urb2).unwrap().unwrap();
    assert!(proxy.handle_usbip_command(cmd2).unwrap().is_empty());

    // Client registers AirPods Max (0x200A) and subscribes.
    let rsp = proxy.handle_ipc_request(Request::Subscribe {
        bd_addr: addr,
        pid: 0x200a,
    });
    assert!(matches!(rsp, Response::DeviceState(_)));

    // Pump 1: HCI Connection Complete + Encryption Change -> L2CAP Connection Request
    // flushed immediately -> peer replies Connection Response + Config Request ->
    // Mux handles them and queues Config Request + Config Response -> flushed at end.
    let (win_replies, _) = proxy.pump_controller().unwrap();
    assert_eq!(win_replies.len(), 2);

    // Pump 2: peer Config Response -> AAP becomes Ready -> HELLO + SUBSCRIBE sent!
    let (win_replies2, notices2) = proxy.pump_controller().unwrap();
    assert!(win_replies2.is_empty()); // All L2CAP signaling/AAP packets stripped from Windows!
    assert!(notices2
        .iter()
        .any(|n| matches!(n, MuxNotice::AapReady { pid: 0x200a, .. })));

    // Pump 3: initial ListeningMode(Transparent) from fake AirPods Max.
    let (win_replies3, _) = proxy.pump_controller().unwrap();
    assert!(win_replies3.is_empty());
    let state = proxy.snapshot(addr, 0x200a);
    assert_eq!(state.mode, Some(Mode::Transparent));
    assert!(proxy.transport.acl_out.iter().any(|p| p.ends_with(&HELLO)));

    // Client switches mode to ANC (Cancel) -> confirmed by headphones!
    let set_rsp = proxy.handle_ipc_request(Request::SetMode {
        bd_addr: addr,
        pid: 0x200a,
        mode: Mode::Cancel,
    });
    assert!(matches!(set_rsp, Response::DeviceState(_)));
    let (win_replies4, _) = proxy.pump_controller().unwrap();
    assert!(win_replies4.is_empty());
    assert_eq!(proxy.snapshot(addr, 0x200a).mode, Some(Mode::Cancel));
}
