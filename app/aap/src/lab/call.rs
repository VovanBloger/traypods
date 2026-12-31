use super::*;
use crate::{
    guard::{Outcome, Stop, Supervisor},
    order::{Client, Menu, Pair},
    proxy::ProxyCore,
};
pub type Rig = Session<Radio>;
pub fn prepared() -> Result<Rig> {
    let mut s = Session::new(Radio::new(), 0);
    attach(&mut s, 0)?;
    s.attached().unwrap().transport.prepare();
    let mut events = Vec::new();
    for seq in 0..9 {
        events.extend(frames::read(seq, 1));
    }
    let initial = s.step(&events, 1)?;
    if initial.len() != 9 || initial[0][57] != 7 || initial.iter().any(|b| !frames::valid(b)) {
        return Err("initial pairing or credit limit");
    }
    Ok(s)
}
pub struct Window {
    pub client: Client,
    pub menu: Menu,
}
impl Window {
    pub fn new(h: u16, now: u64) -> Self {
        let pair = Pair::new(
            ADDR + u64::from(h - MAX),
            if h == MAX { 0x200a } else { 0x2014 },
        )
        .unwrap();
        Self {
            client: Client::new(pair),
            menu: Menu::open(pair, now),
        }
    }
    pub fn exchange(
        &mut self,
        s: &mut Rig,
        now: u64,
        choice: Option<Mode>,
    ) -> Result<Option<Mode>> {
        let q = self
            .client
            .request(choice)
            .map_err(|_| "client not ready")?;
        let r = self
            .menu
            .call(s.attached().ok_or("disconnected")?, now, &q)
            .map_err(|_| "change refused")?;
        self.client.reply(&r).map_err(|_| "reply did not match")
    }
}
pub fn pair(s: &mut Rig) -> Result<(Window, Window)> {
    let mut first = Window::new(MAX, 2);
    let mut second = Window::new(PRO, 2);
    first.exchange(s, 2, None)?;
    second.exchange(s, 2, None)?;
    for n in 3..25 {
        if !s.step(&[], n)?.is_empty() {
            return Err("unexpected host data");
        }
    }
    if first.exchange(s, 25, None)? != Some(Mode::Transparent)
        || second.exchange(s, 25, None)? != Some(Mode::Off)
    {
        return Err("pair handshake");
    }
    Ok((first, second))
}
pub fn choose(s: &mut Rig) -> Result<()> {
    let (mut first, mut second) = pair(s)?;
    first.exchange(s, 26, Some(Mode::Cancel))?;
    second.exchange(s, 26, Some(Mode::Transparent))?;
    if first.client.confirmed().is_some() || second.client.confirmed().is_some() {
        return Err("premature success");
    }
    for n in 27..31 {
        s.step(&[], n)?;
    }
    first.exchange(s, 31, None)?;
    second.exchange(s, 31, None)?;
    if first.client.confirmed() != Some(Mode::Cancel)
        || second.client.confirmed() != Some(Mode::Transparent)
    {
        return Err("failed confirmation");
    }
    let mut off = Window::new(PRO, 32);
    off.exchange(s, 32, None)?;
    off.exchange(s, 32, Some(Mode::Off))?;
    for n in 33..36 {
        s.step(&[], n)?;
    }
    off.exchange(s, 36, None)?;
    let core = s.attached().unwrap();
    if off.client.confirmed() != Some(Mode::Off)
        || core.transport.peers[0].commands != 1
        || core.transport.peers[1].commands != 2
        || core.transport.peers[0].mode != 2
    {
        return Err("wrong headphones");
    }
    Ok(())
}
// Pause voice at a clean boundary before each explicit simulated click.
// Step the independent host and headset queues, then wait for a new report.
fn change_between_calls(s: &mut Rig, h: u16, now: u64) -> Result<()> {
    let disabled = s.step(&frames::alt(71, 0), now)?;
    if disabled.len() != 1 || !frames::valid(&disabled[0]) {
        return Err("stop between calls");
    }
    let mut control = Window::new(h, now);
    let next = match control.exchange(s, now, None)? {
        Some(Mode::Off) => Mode::Cancel,
        Some(Mode::Cancel) => Mode::Transparent,
        Some(Mode::Transparent) => Mode::Off,
        _ => return Err("missing initial mode"),
    };
    control.exchange(s, now, Some(next))?;
    for _ in 0..3 {
        s.step(&[], now)?;
    }
    control.exchange(s, now, None)?;
    if control.client.confirmed() != Some(next) {
        return Err("unconfirmed interval click");
    }
    let enabled = s.step(&frames::alt(72, 2), now)?;
    if enabled.len() != 1 || !frames::valid(&enabled[0]) {
        return Err("resume between calls");
    }
    Ok(())
}

pub struct Stats {
    pub frames: usize,
    pub confirmations: u32,
    pub replies: usize,
    pub sent: usize,
    pub received: usize,
    pub cycles: u32,
    pub recoveries: u32,
}
fn clean(p: &ProxyCore<Radio>) -> bool {
    p.pending_count() == 0 && p.next_deadline().is_none() && p.transport.voice.is_empty()
}
pub fn run(frames: usize, cycles: u32) -> Result<Stats> {
    run_clocked(frames, cycles, |_| Ok(()))
}
pub fn run_clocked(
    frames: usize,
    cycles: u32,
    mut step: impl FnMut(usize) -> Result<()>,
) -> Result<Stats> {
    measured(frames, cycles, |i, end| if end { Ok(()) } else { step(i) })
}
pub fn measured(
    frames: usize,
    cycles: u32,
    mut step: impl FnMut(usize, bool) -> Result<()>,
) -> Result<Stats> {
    if frames > 28_800_000 || cycles > 10000 {
        return Err("lab bounds");
    }

    let mut h = Machine::new();
    let mut w = Supervisor::default();
    let mut lease = w
        .start(&mut h, device(), id(1), 0)
        .map_err(|_| "guard start")?;
    let mut s = prepared()?;
    choose(&mut s)?;
    let open = s.step(&frames::alt(42, 2), 40)?;
    if open.len() != 1 || !frames::valid(&open[0]) {
        return Err("voice alt");
    }
    let mut replies = 0;
    let mut confirmations = 3;
    for i in 0..frames {
        step(i, false)?;
        let now = 41 + (i as u64) * 3;
        if i % 256 == 0 {
            w.heartbeat(&mut h, &mut lease, now)
                .map_err(|_| "guard pulse")?;
        }
        if i != 0 && i % 300_000 == 0 {
            change_between_calls(&mut s, if (i / 300_000) % 2 == 1 { MAX } else { PRO }, now)?;
            confirmations += 1;
        }
        replies += frames::step(&mut s, now, i, true)?;
        step(i, true)?;
    }
    let end = 45 + frames as u64 * 3;
    s.step(&frames::alt(43, 0), end)?;
    let p = s.attached().unwrap();
    if !clean(p)
        || p.transport.sent != frames * 51
        || p.transport.received != frames * 51
        || p.voice_active()
    {
        return Err("unclean call end");
    }
    if p.transport.peers.iter().map(|p| p.commands).sum::<u32>() != confirmations {
        return Err("duplicate or missing mode commands");
    }
    let (sent, received) = (p.transport.sent, p.transport.received);
    if w.stop(&mut h, lease, &mut s, Stop::Close) != Ok(Outcome::Restored) {
        return Err("normal exit");
    }
    for n in 0..cycles {
        let start = end + u64::from(n) * 4000;
        let lease = w
            .start(&mut h, device(), id(u64::from(n) + 2), start)
            .map_err(|_| "resume")?;
        let mut session = Session::new(Radio::new(), start);
        attach(&mut session, start)?;
        session.step(&frames::alt(44, 2), start + 1)?;
        session.attached().unwrap().transport.drop_transfer = true;
        session.step(&frames::voice(45, true, 0), start + 2)?;
        let result = match n % 4 {
            0 => w.stop(&mut h, lease, &mut session, Stop::Suspend),
            1 => w.stop(&mut h, lease, &mut session, Stop::Lost),
            2 => {
                drop(session);
                w.check(&mut h, start + 3001, false)
            }
            _ => {
                drop(session);
                w = Supervisor::default();
                w.check(&mut h, start + 10, true)
            }
        };
        if result != Ok(Outcome::Restored) || h.current != Binding::Original || h.record.is_some() {
            return Err("recovery");
        }
    }
    Ok(Stats {
        frames,
        confirmations,
        replies,
        sent,
        received,
        cycles,
        recoveries: h.restores,
    })
}
/// The simulated guard wakes once a second. An idle session has no reason
/// to poll the HCI queues or submit audio while there are no I/O events.
pub fn idle(wakes: u32, mut wait: impl FnMut(u32) -> Result<()>) -> Result<()> {
    if wakes > 3600 {
        return Err("idle bound");
    }
    let mut host = Machine::new();
    let mut guard = Supervisor::default();
    let mut lease = guard
        .start(&mut host, device(), id(1), 0)
        .map_err(|_| "idle guard")?;
    let mut s = prepared()?;
    drop(pair(&mut s)?);
    let initial = s.attached().unwrap().transport.private_writes;
    for i in 1..=wakes {
        if s.deadline().is_some() {
            return Err("unexpected idle work");
        }
        wait(i)?;
        let now = u64::from(i) * 1000;
        guard
            .heartbeat(&mut host, &mut lease, now)
            .map_err(|_| "lost idle heartbeat")?;
        if guard.check(&mut host, now, false) != Ok(Outcome::Watching) {
            return Err("idle recovery");
        }
    }
    let state = s.attached().unwrap();
    if state.transport.private_writes != initial || state.transport.calls != 0 || !clean(state) {
        return Err("idle activity");
    }
    if guard.stop(&mut host, lease, &mut s, Stop::Close) != Ok(Outcome::Restored) {
        return Err("idle handback");
    }
    Ok(())
}
#[test]
fn no_idle_radio_polling_for_a_simulated_hour() {
    let mut calls = 0;
    idle(3600, |i| {
        calls += 1;
        assert_eq!(i, calls);
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, 3600);
}
#[test]
fn cross_device_call_and_resume_smoke() {
    let stats = run(32, 12).unwrap();
    assert_eq!(stats.sent, 1632);
    assert_eq!(stats.replies, 448);
}

#[test]
fn confirmed_changes_between_short_calls_do_not_reset_media_positions() {
    let mut s = prepared().unwrap();
    choose(&mut s).unwrap();
    s.step(&frames::alt(71, 2), 40).unwrap();
    for i in 0..96 {
        change_between_calls(&mut s, if i % 2 == 0 { MAX } else { PRO }, 41 + i as u64).unwrap();
        frames::step(&mut s, 41 + i as u64, i, true).unwrap();
    }
    let r = &s.attached().unwrap().transport;
    assert_eq!((r.sent, r.received), (4896, 4896));
    assert_eq!((r.peers[0].commands, r.peers[1].commands), (49, 50));
}
