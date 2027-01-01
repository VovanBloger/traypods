//! From the real tray job through an isolated local message pipe to the
//! synthetic USB radio, including the delayed headset report and menu check.
use super::super::{
    tests::{max, until},
    wpods::tests::{client, fixture, receive, send},
    Job, Target,
};
use super::*;
use crate::{
    devices::{Device, Kind},
    os::Handle,
};
use traypods_aap::{
    lab::{
        self,
        call::{self, Rig},
        MAX,
    },
    order::Menu,
};

// The compact menu and the isolated engine are separate crates. A change to
// either list of supported models or choice ordering must be visible here.
#[test]
fn model_gate_and_three_choice_codes_match_the_engine_exhaustively() {
    let mut dev = max();
    let mut count = 0;
    for pid in u16::MIN..=u16::MAX {
        dev.apple = Some(pid);
        dev.kind = Kind::Max;
        let max = Target::eligible(&dev).is_some();
        dev.kind = Kind::Buds;
        let buds = Target::eligible(&dev).is_some();
        let accepted = Pair::new(0x0200_0000_0001, pid).is_some();
        assert!(!(max && buds), "{pid:04x} in both device families");
        assert_eq!(accepted, max || buds, "{pid:04x} model mismatch");
        count += usize::from(accepted);
    }
    assert_eq!(count, 8);
    let wire = [Wire::Off, Wire::Transparent, Wire::Cancel];
    for ((choice, label), mode) in super::super::CHOICES.into_iter().zip(wire) {
        assert_eq!(mode.menu_label(), crate::i18n::text(label));
        assert_eq!(Wire::decode(choice as u8), Some(mode));
        assert_eq!(Reading::decode(mode.wire()), Some(Reading::Known(choice)));
    }
    assert_eq!(
        Reading::decode(Wire::Adaptive.wire()),
        Some(Reading::Adaptive)
    );
}

struct Peer {
    server: Handle,
    job: Job,
    menu: Menu,
    device: Device,
}
impl Peer {
    fn open(rig: &mut Rig, n: u64, t: u64, same: bool) -> Self {
        let mut device = max();
        if n == 1 {
            device.apple = Some(0x2014);
            device.kind = Kind::Buds;
            device.name = "AirPods Pro 2".into();
            device.id = "test-only-pro2".into();
        }
        let pair = Pair::new(lab::ADDR + n, device.apple.unwrap()).unwrap();
        let target = Target::new(&device).unwrap();
        let (server, path) = fixture();
        let io = client(&path);
        let job = Job::spawn(target, move |_, s| exchange(&io, pair, s, &|| same)).unwrap();
        let hello = receive(&server);
        assert!(Menu::admit(&hello, &[], t).is_err());
        let other = Pair::new(lab::ADDR + 2, 0x200a).unwrap();
        assert!(Menu::admit(&hello, &[other], t).is_err());
        let mut menu = Menu::admit(&hello, &[pair], t).unwrap();
        let answer = menu.call(rig.attached().unwrap(), t, &hello).unwrap();
        send(&server, &answer);
        Self {
            server,
            job,
            menu,
            device,
        }
    }
    fn step(&mut self, r: &mut Rig, now: u64) {
        let q = receive(&self.server);
        let answer = self.menu.call(r.attached().unwrap(), now, &q).unwrap();
        send(&self.server, &answer);
    }
    fn expect(&self, m: Mode) {
        until(|| self.job.current() == Some(Reading::Known(m)));
    }
    fn done(self, expected: Option<Mode>) {
        until(|| self.job.done());
        assert_eq!(self.job.finish(), expected);
        assert!(receive(&self.server).is_empty());
    }
}
#[test]
fn cold_attach_two_local_pipes_three_choices_and_only_new_reports() {
    let mut r = call::prepared().unwrap();
    let mut a = Peer::open(&mut r, 0, 2, true);
    let mut b = Peer::open(&mut r, 1, 2, true);
    assert_eq!(a.job.current(), None);
    assert_eq!(b.job.current(), None);
    assert!(!a.job.start(&a.device, Mode::Cancel));
    for tick in 3..25 {
        r.step(&[], tick).unwrap();
    }
    a.step(&mut r, 25);
    b.step(&mut r, 25);
    a.expect(Mode::Transparent);
    b.expect(Mode::Off);
    assert!(!a.job.start(&b.device, Mode::Cancel));
    assert!(a.job.start(&a.device, Mode::Cancel));
    assert!(b.job.start(&b.device, Mode::Transparent));
    assert!(!a.job.start(&a.device, Mode::Off));
    a.step(&mut r, 26);
    b.step(&mut r, 26);
    assert!(!a.job.done() && !b.job.done());
    for tick in 27..31 {
        r.step(&[], tick).unwrap();
    }
    a.step(&mut r, 31);
    b.step(&mut r, 31);
    a.done(Some(Mode::Cancel));
    b.done(Some(Mode::Transparent));
    let mut c = Peer::open(&mut r, 1, 32, true);
    c.expect(Mode::Transparent);
    assert!(c.job.start(&c.device, Mode::Off));
    c.step(&mut r, 33);
    for t in 34..37 {
        r.step(&[], t).unwrap();
    }
    c.step(&mut r, 37);
    c.done(Some(Mode::Off));
    let radio = &r.attached().unwrap().transport;
    assert_eq!(radio.peers[0].commands, 1);
    assert_eq!(radio.peers[1].commands, 2);
    assert_eq!((radio.peers[0].mode, radio.peers[1].mode), (2, 1));
}

#[test]
fn hardware_button_refresh_noop_click_and_dismissal_produce_zero_writes() {
    let mut r = call::prepared().unwrap();
    call::pair(&mut r).unwrap();
    let mut a = Peer::open(&mut r, 0, 30, true);
    a.expect(Mode::Transparent);
    r.attached().unwrap().transport.button(MAX, 2);
    r.step(&[], 31).unwrap();
    a.step(&mut r, 32);
    a.expect(Mode::Cancel);
    assert!(a.job.start(&a.device, Mode::Cancel));
    a.step(&mut r, 33);
    a.done(Some(Mode::Cancel));
    let b = Peer::open(&mut r, 0, 35, true);
    b.expect(Mode::Cancel);
    drop(b.job);
    assert!(receive(&b.server).is_empty());
    assert_eq!(r.attached().unwrap().transport.peers[0].commands, 0);
}

#[test]
fn endpoint_change_or_stale_pair_never_writes() {
    let mut r = call::prepared().unwrap();
    call::pair(&mut r).unwrap();
    let a = Peer::open(&mut r, 0, 26, false);
    a.expect(Mode::Transparent);
    assert!(a.job.start(&a.device, Mode::Off));
    a.done(None);
    let mut b = Peer::open(&mut r, 0, 27, true);
    b.expect(Mode::Transparent);
    r.attached().unwrap().transport.button(MAX, 2);
    r.step(&[], 28).unwrap();
    assert!(b.job.start(&b.device, Mode::Off));
    let q = receive(&b.server);
    assert!(b.menu.call(r.attached().unwrap(), 29, &q).is_err());
    drop(b.server);
    until(|| b.job.done());
    assert_eq!(b.job.finish(), None);
    assert_eq!(r.attached().unwrap().transport.peers[0].commands, 0);
}
#[test]
fn no_unconfirmed_success_or_automatic_retry_when_the_peer_exits() {
    let mut r = call::prepared().unwrap();
    call::pair(&mut r).unwrap();
    let mut a = Peer::open(&mut r, 0, 26, true);
    a.expect(Mode::Transparent);
    r.attached().unwrap().transport.drop_ack = true;
    assert!(a.job.start(&a.device, Mode::Cancel));
    a.step(&mut r, 27);
    r.step(&[], 28).unwrap();
    a.step(&mut r, 29);
    assert!(!a.job.done());
    drop(a.server);
    until(|| a.job.done());
    assert_eq!(a.job.finish(), None);
    assert_eq!(r.attached().unwrap().transport.peers[0].commands, 1);
}
#[test]
fn wrong_mode_owner_and_truncated_response_invalidate_the_menu() {
    for k in [0, 1, 2] {
        let mut r = call::prepared().unwrap();
        call::pair(&mut r).unwrap();
        let mut a = Peer::open(&mut r, 0, 26, true);
        a.expect(Mode::Transparent);
        let q = receive(&a.server);
        let mut response = a.menu.call(r.attached().unwrap(), 27, &q).unwrap();
        match k {
            0 => response[28] ^= 2,   // device address
            1 => response[8] ^= 0x11, // generation
            _ => response.truncate(5),
        }
        send(&a.server, &response);
        a.done(None);
        assert_eq!(r.attached().unwrap().transport.peers[0].commands, 0);
    }
}

mod process;
