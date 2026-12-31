use super::*;
use crate::controller::{ENUM_SIZE, ITEM};
use std::collections::VecDeque;

#[derive(Default)]
struct Script {
    views: VecDeque<Vec<u8>>,
    changes: Vec<Op>,
    imports: Option<Vec<u8>>,
    fail_cancel: bool,
    settles: usize,
    retries: usize,
}
impl Script {
    fn with(views: Vec<Vec<u8>>) -> Self {
        Self {
            views: views.into(),
            ..Default::default()
        }
    }
}
fn empty() -> Vec<u8> {
    1136u32.to_le_bytes().to_vec()
}
fn view(r: &Record) -> Vec<u8> {
    let (_, snap) = active();
    assert_eq!(&snap, r);
    let mut b = super::super::bus::Bus {
        attached: Some(r.ticket.clone()),
        ..Default::default()
    };
    b.submit(Op::List, &empty(), 4 + 256 * ITEM).unwrap()
}
impl Io for Script {
    fn submit(&mut self, op: Op, b: &[u8], max: usize) -> Result<Vec<u8>> {
        match op {
            Op::List => {
                assert_eq!(op as u32, 0x22e008);
                assert_eq!(b, 1136u32.to_le_bytes());
                assert_eq!(max, 4 + 256 * 1132);
                if self.views.len() > 1 {
                    return Ok(self.views.pop_front().unwrap());
                }
                Ok(self.views.front().cloned().unwrap_or_else(empty))
            }
            Op::ImportOnce | Op::StopRetry => {
                assert_eq!(&b[4..12], &[0; 8]);
                assert_eq!(&b[12..44], b"T0123456789abcdef1234567890abcd\0");
                assert_eq!(&b[44..50], b"42001\0");
                assert_eq!(&b[76..86], b"127.0.0.1\0");
                assert!(b[86..].iter().all(|&v| v == 0));
                self.changes.push(op);
                if op == Op::ImportOnce {
                    assert_eq!((op as u32, b.len(), max), (0x22e018, 1124, 8));
                    return self.imports.take().ok_or("lost attach response");
                }
                assert_eq!((op as u32, b.len(), max), (0x22e014, 1108, 1108));
                let mut reply = b.to_vec();
                if self.fail_cancel {
                    reply[76] = 0;
                }
                if self.retries > 0 {
                    reply[1104] = 1;
                    self.retries -= 1;
                }
                Ok(reply)
            }
        }
    }
    fn settle(&mut self, _: &Ticket) {
        self.settles += 1;
    }
}
fn reply(port: u32) -> Vec<u8> {
    [1124u32.to_le_bytes(), port.to_le_bytes()].concat()
}
#[test]
fn golden_abi_attach_needs_matching_requery() {
    assert_eq!((ENUM_SIZE, ITEM), (1136, 1132));
    let r = record();
    let mut io = Script::with(vec![empty(), view(&r)]);
    io.imports = Some(reply(7));
    assert_eq!(controller::attach(&mut io, &r), Ok(7));
    assert_eq!(io.changes, [Op::ImportOnce]);
    for answer in [
        vec![],
        vec![0; 4],
        reply(0),
        reply(257),
        reply(8),
        vec![0; 9],
    ] {
        let mut io = Script::with(vec![empty(), view(&r)]);
        io.imports = Some(answer);
        assert!(controller::attach(&mut io, &r).is_err())
    }
    let mut io = Script {
        imports: Some(reply(7)),
        ..Default::default()
    };
    assert!(controller::attach(&mut io, &r).is_err());
}
#[test]
fn duplicate_claim_and_wrong_virtual_identity_never_attach() {
    let r = record();
    for corrupt in [
        None,
        Some(40),
        Some(72),
        Some(1100),
        Some(1104),
        Some(1108),
        Some(1110),
    ] {
        let mut tab = view(&r);
        if let Some(i) = corrupt {
            tab[4 + i] ^= 0x80;
        }
        let mut io = Script::with(vec![tab]);
        assert!(controller::attach(&mut io, &r).is_err());
        assert!(io.changes.is_empty());
    }
}
#[test]
fn malformed_and_duplicate_ports_and_duplicate_locations_fail_closed() {
    let r = record();
    let v = view(&r);
    for len in [0, 1, 2, 3, 5, 28, v.len() - 1] {
        assert!(controller::lookup(&mut Script::with(vec![v[..len].to_vec()]), &r).is_err())
    }
    for port in [0u32, 7, 8, 257, u32::MAX] {
        let mut tab = v.clone();
        tab.extend(port.to_le_bytes());
        tab.extend(&v[8..]);
        assert!(controller::lookup(&mut Script::with(vec![tab]), &r).is_err());
    }
    for span in [8..40, 40..72, 72..1097] {
        let mut tab = v.clone();
        tab[span.start + 4..span.end + 4].fill(b'x');
        assert!(controller::lookup(&mut Script::with(vec![tab]), &r).is_err())
    }
}
#[test]
fn reused_port_never_receives_a_port_only_command() {
    let r = record();
    let mut other = view(&r);
    other[4 + 10] = b'a';
    let mut io = Script::with(vec![view(&r), other.clone()]);
    controller::disconnect(&mut io, &r).unwrap();
    assert!(io.settles >= 3);
    assert!(io.changes.iter().all(|op| *op == Op::StopRetry));
    assert_eq!(io.views.front(), Some(&other));
    assert_eq!(controller::lookup(&mut io, &r), Ok(None));
}
#[test]
fn late_retry_must_settle_before_releasing_a_lease() {
    let r = record();
    let mut io = Script::with(vec![view(&r), empty()]);
    io.retries = 4;
    controller::disconnect(&mut io, &r).unwrap();
    assert_eq!(io.settles, 7);
    let mut busy = Script::with(vec![view(&r)]);
    assert!(controller::disconnect(&mut busy, &r).is_err());
    assert_eq!(busy.settles, 25);
    let mut foreign = Script {
        fail_cancel: true,
        ..Default::default()
    };
    assert!(controller::disconnect(&mut foreign, &r).is_err());
}
#[test]
fn moving_the_same_grant_to_another_port_is_not_success() {
    let r = record();
    let mut moved = view(&r);
    moved[4] = 8;
    let mut io = Script::with(vec![view(&r), moved]);
    assert!(controller::disconnect(&mut io, &r).is_err());
    assert_eq!(io.changes, [Op::StopRetry]);
}
