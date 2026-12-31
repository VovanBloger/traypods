use super::*;
use crate::usbip::IsoPacketDesc;
use alloc::collections::VecDeque;

#[derive(Default)]
struct Fake {
    active: u8,
    running: Vec<Transfer>,
    done: VecDeque<Completion>,
    cancelled: Vec<u64>,
}
impl VoiceIo for Fake {
    fn select_alt(&mut self, alt: u8) -> Result<Option<Format>> {
        if alt == 0 {
            self.active = 0;
            return Ok(None);
        }
        let bytes = match alt {
            1 => 9,
            2 => 17,
            3 => 25,
            4 => 33,
            5 => 49,
            _ => return Err("alt"),
        };
        self.active = alt;
        let pipe = Channel {
            endpoint: 3,
            interval: 1,
            bytes,
        };
        Ok(Some(Format {
            input: pipe,
            output: pipe,
        }))
    }
    fn start_voice(&mut self, t: Transfer) -> Result<()> {
        self.running.push(t);
        Ok(())
    }
    fn take_voice(&mut self) -> Result<Option<Completion>> {
        Ok(self.done.pop_front())
    }
    fn cancel_voice(&mut self, id: u64) -> Result<()> {
        self.cancelled.push(id);
        self.running.retain(|t| t.token != id);
        Ok(())
    }
}
fn set() -> (Voice, Fake, Vec<Vec<u8>>) {
    let (mut v, mut io, mut out) = (Voice::default(), Fake::default(), vec![]);
    v.select(&mut io, 2, &mut out).unwrap();
    (v, io, out)
}
fn request(id: u32, input: bool) -> CmdSubmit {
    CmdSubmit {
        seqnum: id,
        devid: 65537,
        direction: u32::from(input),
        ep: 3,
        transfer_flags: 2,
        transfer_buffer_length: 51,
        start_frame: 2,
        number_of_packets: 3,
        interval: 1,
        setup: [0; 8],
        payload: if input {
            vec![]
        } else {
            (0..51).map(|i| i as u8).collect()
        },
        iso: (0..3)
            .map(|i| IsoPacketDesc {
                offset: i * 17,
                length: 17,
                actual_length: 0,
                status: 0,
            })
            .collect(),
    }
}
fn field(b: &[u8], i: usize) -> i32 {
    i32::from_be_bytes(b[i..i + 4].try_into().unwrap())
}
fn okay(id: u64) -> Completion {
    Completion {
        token: id,
        status: 0,
        packets: (0..3)
            .map(|i| Packet {
                offset: i * 17,
                length: 17,
                status: 0,
            })
            .collect(),
        data: vec![],
    }
}
#[test]
fn full_duplex_distinguishes_in_and_out_and_excludes_input_padding() {
    let (mut v, mut io, mut replies) = set();
    assert!(v.submit(&mut io, request(10, false), 0).is_none());
    assert!(v.submit(&mut io, request(11, true), 0).is_none());
    v.poll(&mut io, 1, &mut replies).unwrap();
    assert!(replies.is_empty());
    assert_eq!(io.running[0].data, request(10, false).payload);
    assert!(io.running[1].data.is_empty());
    let mut rx = okay(io.running[1].token);
    rx.data = vec![0xed; 51];
    rx.data[0..2].copy_from_slice(&[12, 34]);
    rx.data[34..37].copy_from_slice(&[56, 78, 90]);
    rx.packets[0].length = 2;
    rx.packets[1].status = -18;
    rx.packets[2].length = 3;
    io.done.push_back(rx);
    io.done.push_back(okay(io.running[0].token));
    v.poll(&mut io, 2, &mut replies).unwrap();
    let read = &replies[0];
    let write = &replies[1];
    assert_eq!(field(read, 4), 11);
    assert_eq!(field(read, 24), 5);
    assert_eq!(field(read, 36), 1);
    assert_eq!(&read[48..53], &[12, 34, 56, 78, 90]);
    assert_eq!(read.len(), 53 + 48);
    assert_eq!(field(read, 53 + 16 + 12), -18);
    assert_eq!(field(read, 53 + 32), 34);
    assert_eq!(field(read, 53 + 32 + 8), 3);
    assert_eq!(field(write, 4), 10);
    assert_eq!(field(write, 24), 51);
    assert_eq!(write.len(), 48 + 3 * 16);
    assert_eq!(&write[8..20], &[0; 12]);
    assert_eq!(v.pending(), 0);
}
#[test]
fn incomplete_write_and_bad_offsets_never_return_success() {
    for problem in 0..6 {
        let (mut v, mut io, mut out) = set();
        v.submit(&mut io, request(27, problem > 0), 0);
        let mut x = okay(io.running[0].token);
        if problem > 0 {
            x.data = vec![41; 51];
        }
        match problem {
            0 => x.packets[0].length = 0,
            1 => x.packets[1].offset = u32::MAX,
            2 => x.packets[1].offset = 2,
            3 => x.packets[1].length = 18,
            4 => x.packets.clear(),
            _ => x.status = -5,
        }
        io.done.push_back(x);
        v.poll(&mut io, 1, &mut out).unwrap();
        assert!(field(&out[0], 20) < 0);
        assert_eq!(field(&out[0], 24), 0);
        assert_eq!(field(&out[0], 36), 3);
    }
}
#[test]
fn changing_voice_alt_drains_before_switch_and_rejects_old_tokens() {
    let (mut v, mut io, mut out) = set();
    for id in 0..3 {
        v.submit(&mut io, request(id, false), 0);
    }
    let first = io.running[0].token;
    v.select(&mut io, 3, &mut out).unwrap();
    assert!(io.running.is_empty());
    assert_eq!(io.cancelled.len(), 3);
    assert_eq!(io.active, 3);
    assert!(out.iter().all(|x| field(x, 20) == INTERRUPTED));
    out.clear();
    v.submit(&mut io, request(0, false), 10);
    let current = io.running[0].token;
    assert_ne!(current, first);
    io.done.push_back(okay(first));
    v.poll(&mut io, 10, &mut out).unwrap();
    assert!(out.is_empty());
    assert!(v.has(0));
    io.done.push_back(okay(current));
    v.poll(&mut io, 11, &mut out).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(field(&out[0], 24), 51);
}
#[test]
fn bounded_queues_do_not_starve_the_opposite_direction_and_time_out() {
    let (mut v, mut io, mut out) = set();
    for id in 1..=MAX_PENDING {
        assert!(v.submit(&mut io, request(id as u32, true), 17).is_none());
    }
    let x = v.submit(&mut io, request(92, true), 17).unwrap();
    assert_eq!(field(&x, 20), BUSY);
    assert!(v.submit(&mut io, request(100, false), 19).is_none());
    assert_eq!(v.deadline(), Some(517));
    assert!(v.unlink(&mut io, 1).unwrap());
    assert!(!v.unlink(&mut io, 1).unwrap());
    v.poll(&mut io, 517, &mut out).unwrap();
    assert_eq!(out.len(), MAX_PENDING - 1);
    assert_eq!(v.pending(), 1);
    assert!(out.iter().all(|x| field(x, 20) == -110));
    v.select(&mut io, 0, &mut out).unwrap();
    assert_eq!(io.active, 0);
    assert_eq!(v.deadline(), None);
    assert_eq!(
        field(&v.submit(&mut io, request(28, true), 518).unwrap(), 20),
        UNSUPPORTED
    );
}
#[test]
fn invalid_slot_shape_stops_before_submit() {
    let (mut v, mut io, _) = set();
    for i in 0..5 {
        let mut r = request(92, false);
        match i {
            0 => r.iso[0].length = 18,
            1 => r.iso[1].offset = u32::MAX,
            2 => r.iso[1].offset = 6,
            3 => r.iso[2].length = 16,
            _ => r.ep = 1,
        }
        assert_eq!(field(&v.submit(&mut io, r, 4).unwrap(), 20), BAD);
    }
    assert!(io.running.is_empty());
}
