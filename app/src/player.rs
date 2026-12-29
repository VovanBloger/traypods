//! Renew the 60/20 ms player only on the owner's A2DP link. The monitor on
//! the Mini remains autonomous: no heartbeat means the stock player returns.
use crate::{
    audio, blue,
    os::{self, Stop, Task},
    station::{adb::Pulse, valid_mac, Station},
};
use alloc::{string::String, sync::Arc};
use windows_sys::{core::GUID, Win32::System::Com::CoCreateGuid};
const INTERVAL: u64 = 1800;
const RESPONSE: u64 = 2200;
const STALE: u64 = 5800;
const PREFIX: &str = "/tmp/mini2-play-";
fn directory() -> Option<String> {
    let mut id = GUID::from_u128(0);
    if unsafe { CoCreateGuid(&mut id) } < 0 {
        return None;
    }
    let key = ((id.data1 as u128) << 96)
        | ((id.data2 as u128) << 80)
        | ((id.data3 as u128) << 64)
        | u64::from_be_bytes(id.data4) as u128;
    Some(format!("{PREFIX}{key:032x}"))
}
fn launch(mac: &str, radio: u64, dir: &str) -> Option<String> {
    let key = dir.strip_prefix(PREFIX)?;
    if !valid_mac(mac)
        || key.len() != 32
        || !key
            .as_bytes()
            .iter()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return None;
    }
    let peer = blue::peer(radio, ':')?;
    let script = include_str!("../radio/short-buffer.sh")
        .replace('\r', "")
        .replace('\'', "'\\''");
    let cmd=format!("nohup setsid /bin/sh -c '{script}' mini2 {mac} {peer} {dir} </dev/null >/dev/null 2>&1 & i=0; while [ ! -d {dir} ] && [ \"$i\" -lt 20 ]; do usleep 80000; i=$((i+1)); done; [ -d {dir} ] && echo ARMED");
    (cmd.len() < 3980).then_some(cmd)
}
fn pulse(dir: &str) -> String {
    format!("cd {dir} || exit 1; stty -echo 2>/dev/null; echo OPEN; while IFS= read -r line; do [ \"$line\" = KEEP ] && [ ! -e finish ] || break; : >pulse || break; i=0; while [ ! -f active ] && [ \"$i\" -lt 28 ]; do usleep 50000; i=$((i+1)); done; [ -f active ] && echo HELD || break; done")
}
fn finish(dir: &str) -> String {
    format!("if [ -d {dir} ]; then : >{dir}/finish; fi; i=0; while [ -d {dir} ] && [ \"$i\" -lt 18 ]; do usleep 50000; i=$((i+1)); done; [ -d {dir} ] || echo RELEASED")
}

#[derive(Default)]
struct Reporter {
    last: Option<&'static str>,
}
fn status(state: &str) -> String {
    let (buffer, period) = if state == "active" {
        ("60", "20")
    } else {
        ("null", "null")
    };
    format!(
        r#"{{"state":"{state}","at":"{}","bufferMs":{buffer},"periodMs":{period},"adbClient":"rust"}}"#,
        os::now()
    )
}
impl Reporter {
    fn report(&mut self, s: &'static str) {
        if self.last == Some(s) {
            return;
        }
        self.last = os::atomic_report("bluetooth-playback.json", &status(s)).then_some(s);
    }
}
trait Transport {
    fn now(&self) -> u64;
    fn stopped(&self) -> bool;
    fn connected(&self) -> bool;
    fn wait(&self, n: u32);
    fn heartbeat(&mut self, remaining: u64) -> bool;
    fn close(&mut self);
    fn report(&mut self, s: &'static str);
    fn release(&self) -> bool;
}
// Only one serial worker owns a lease from ARMED until RELEASED. A cancelled
// worker still attempts one bounded release with an independent timeout.
fn hold(link: &mut impl Transport) {
    let mut good = link.now();
    let mut due = good;
    let mut check = good;
    while !link.stopped() {
        let t = link.now();
        let elapsed = t.saturating_sub(good);
        if elapsed >= STALE {
            break;
        }
        if t >= check {
            if !link.connected() {
                break;
            }
            check = t + 1100;
        }
        if t >= due {
            if link.heartbeat(STALE - elapsed) {
                good = link.now();
                due = good + INTERVAL;
                link.report("active");
            } else {
                link.close();
                due = link.now() + 300;
            }
            continue;
        }
        link.wait((due.min(check).min(good + STALE) - t) as u32)
    }
    link.close();
    link.report("releasing");
    let ok = link.release();
    link.report(if ok { "released" } else { "expiring" });
}
struct Session<'a> {
    station: &'a Station,
    dir: &'a str,
    stop: &'a Stop,
    reporter: &'a mut Reporter,
    channel: Option<Pulse>,
}
impl Transport for Session<'_> {
    fn now(&self) -> u64 {
        os::clock()
    }
    fn stopped(&self) -> bool {
        self.stop.stopped()
    }
    fn connected(&self) -> bool {
        audio::connected()
    }
    fn wait(&self, n: u32) {
        self.stop.sleep(n);
    }
    fn heartbeat(&mut self, remaining: u64) -> bool {
        let cutoff = self.stop.shorter(remaining);
        if self.channel.is_none() {
            let Some(c) = self
                .station
                .stream(&pulse(self.dir), &cutoff.shorter(RESPONSE))
            else {
                return false;
            };
            self.channel = Some(c)
        }
        if cutoff.stopped() {
            return false;
        }
        self.channel
            .as_mut()
            .is_some_and(|c| c.keep(&cutoff.shorter(RESPONSE)))
    }
    fn close(&mut self) {
        self.channel.take();
    }
    fn report(&mut self, s: &'static str) {
        self.reporter.report(s)
    }
    fn release(&self) -> bool {
        Stop::new(1300)
            .and_then(|limit| self.station.shell(&finish(self.dir), &limit))
            .is_some_and(|v| v.trim_ascii() == b"RELEASED")
    }
}
fn session(stop: &Stop, reporter: &mut Reporter) -> Option<()> {
    // For buffer adjustments, never power on a disabled radio.
    let host = blue::address()?;
    let station = Station::find(stop).ok()?;
    if stop.stopped() || !audio::connected() {
        return None;
    }
    let dir = directory()?;
    let start = launch(&station.mac, host, &dir)?;
    reporter.report("preparing");
    if station.shell(&start, stop)?.trim_ascii() != b"ARMED" {
        return None;
    }
    hold(&mut Session {
        station: &station,
        dir: &dir,
        stop,
        reporter,
        channel: None,
    });
    Some(())
}
const DISCONNECTED_GUARD_MS: u32 = 5000;
fn wait_disconnected(stop: &Stop, source: Option<&os::Handle>) {
    if let Some(signal) = source {
        stop.sleep_or_event(signal, DISCONNECTED_GUARD_MS);
    } else {
        stop.sleep(1000);
    }
}
fn run(stop: Stop, source: Option<Arc<os::Handle>>) {
    let Some(_com) = audio::Apartment::enter() else {
        return;
    };
    let mut report = Reporter::default();
    while !stop.stopped() {
        let wait = if !audio::connected() {
            report.report("disconnected");
            // The audio callback is advisory. Always verify the actual
            // paired endpoint here and retain a guard against lost events.
            wait_disconnected(&stop, source.as_deref());
            continue;
        } else {
            let held = session(&stop, &mut report).is_some();
            if stop.stopped() {
                break;
            }
            if !held {
                report.report("unavailable");
            }
            if !audio::connected() {
                500
            } else if held && report.last == Some("released") {
                1000
            } else {
                15000
            }
        };
        stop.sleep(wait);
    }
}
#[derive(Default)]
pub struct Player {
    job: Option<(Stop, Task<()>)>,
    changes: Option<Arc<os::Handle>>,
    wanted: bool,
    next: u64,
}
impl Player {
    // Only the desktop integration subscribes to Core Audio events.
    #[allow(dead_code)]
    pub fn with_notifications() -> Self {
        Self {
            changes: os::Handle::auto_event().map(Arc::new),
            ..Self::default()
        }
    }
    #[allow(dead_code)]
    pub fn changed(&self) {
        if let Some(signal) = self.changes.as_ref() {
            signal.set();
        }
    }
    pub fn resume(&mut self) {
        self.wanted = true;
        self.next = 0;
        self.tick()
    }
    pub fn pause(&mut self) {
        self.wanted = false;
        if let Some((s, _)) = &self.job {
            s.cancel()
        }
    }
    pub fn tick(&mut self) {
        if self.job.as_ref().is_some_and(|(_, t)| t.done()) {
            self.job.take();
        }
        if self.job.is_some() || !self.wanted || os::clock() < self.next {
            return;
        }
        self.next = os::clock() + 15000;
        if let Some(s) = Stop::new(u64::MAX) {
            let signal = s.clone();
            let changes = self.changes.clone();
            if let Some(t) = Task::spawn(move || run(signal, changes)) {
                self.job = Some((s, t))
            }
        }
    }
    pub fn shutdown(&mut self) {
        self.pause();
        if let Some((_, task)) = self.job.take() {
            let _ = task.join(1750);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;
    use core::cell::Cell;
    const MAC: &str = "02:00:00:00:00:02";
    const RADIO: u64 = 0x020000000001;
    #[test]
    #[cfg(has_fixture)]
    fn interactive_keep_and_release() {
        let station = Station::fixture();
        let stop = Stop::new(5000).unwrap();
        let dir = "/tmp/mini2-play-0123456789abcdef0123456789abcdef";
        let request = launch(MAC, RADIO, dir).unwrap();
        assert_eq!(
            station.shell(&request, &stop).unwrap().trim_ascii(),
            b"ARMED"
        );
        let mut reporter = Reporter::default();
        let mut link = Session {
            station: &station,
            dir,
            stop: &stop,
            reporter: &mut reporter,
            channel: None,
        };
        for _ in 0..5 {
            assert!(link.heartbeat(2200));
        }
        link.close();
        assert!(link.heartbeat(2200));
        stop.cancel();
        assert!(!link.heartbeat(2200));
        link.close();
        assert!(link.release());
        assert!(reporter.last.is_none());
    }
    #[test]
    fn disconnected_wait_retains_events_but_never_loses_shutdown() {
        let stop = Stop::new(2_000).unwrap();
        let signal = os::Handle::auto_event().unwrap();
        for _ in 0..100 {
            signal.set();
            signal.set();
            wait_disconnected(&stop, Some(&signal));
            assert!(!stop.stopped());
            assert!(!signal.wait(0));
        }
        stop.cancel();
        signal.set();
        wait_disconnected(&stop, Some(&signal));
        assert!(
            signal.wait(0),
            "shutdown has priority over a simultaneous change"
        );
        assert!(stop.stopped());
    }
    #[test]
    fn payload() {
        let dir = directory().unwrap();
        let script = launch(MAC, RADIO, &dir).unwrap();
        assert!(script.len() < 3980);
        assert!(script.contains("--pcm-buffer-time=60000 --pcm-period-time=20000"));
        for part in [
            "02:00:00:00:00:01",
            "Paired: yes",
            "Blocked: no",
            "devices Connected",
            "trap restore EXIT",
            "normal && alone",
            "missed",
        ] {
            assert!(script.contains(part))
        }
        assert!(!script.contains("remount"));
        for bad in [
            "x",
            "/tmp/mini2-play-00",
            &format!("{dir};"),
            &format!("{dir}/.."),
            &format!("{dir}\n"),
        ] {
            assert!(launch(MAC, RADIO, bad).is_none())
        }
        assert!(launch("not-a-mac", RADIO, &dir).is_none());
        assert!(launch(MAC, 0, &dir).is_none());
        assert!(pulse(&dir).contains("KEEP"));
        assert!(finish(&dir).contains("RELEASED"));
        assert!(status("active").contains("\"bufferMs\":60"));
        assert!(status("active").contains("\"adbClient\":\"rust\""));
        assert!(status("expiring").contains("\"bufferMs\":null"));
    }
    struct Fake {
        now: Cell<u64>,
        cancel: u64,
        gone: u64,
        drop_at: usize,
        restore: bool,
        times: Vec<u64>,
        states: Vec<&'static str>,
        closes: usize,
    }
    impl Transport for Fake {
        fn now(&self) -> u64 {
            self.now.get()
        }
        fn stopped(&self) -> bool {
            self.now() >= self.cancel
        }
        fn connected(&self) -> bool {
            self.now() < self.gone
        }
        fn wait(&self, n: u32) {
            assert!(n > 0);
            self.now.set((self.now() + n as u64).min(self.cancel))
        }
        fn heartbeat(&mut self, remaining: u64) -> bool {
            assert!(!self.stopped() && remaining > 0);
            self.times.push(self.now());
            self.times.len() <= self.drop_at
        }
        fn report(&mut self, s: &'static str) {
            self.states.push(s)
        }
        fn release(&self) -> bool {
            assert!(self.closes > 0);
            self.restore
        }
        fn close(&mut self) {
            self.closes += 1
        }
    }
    fn fixture() -> Fake {
        Fake {
            now: Cell::new(0),
            cancel: 5400,
            gone: 6000,
            drop_at: 100,
            restore: true,
            times: vec![],
            states: vec![],
            closes: 0,
        }
    }
    #[test]
    fn lease_renewal() {
        let mut f = fixture();
        hold(&mut f);
        assert_eq!(f.times, [0, 1800, 3600]);
        assert_eq!(f.closes, 1);
        assert!(f.states.ends_with(&["releasing", "released"]));
    }
    #[test]
    fn cancellation_between_launch_and_keep() {
        let mut f = fixture();
        f.cancel = 0;
        hold(&mut f);
        assert!(f.times.is_empty());
        assert_eq!(f.states, ["releasing", "released"]);
    }
    #[test]
    fn disconnect() {
        let mut f = fixture();
        f.gone = 500;
        hold(&mut f);
        assert_eq!(f.times, [0]);
        assert_eq!(f.now(), 1100);
    }
    #[test]
    fn broken_pipe_bound() {
        let mut f = fixture();
        f.cancel = 90000;
        f.gone = 90000;
        f.restore = false;
        f.drop_at = 1;
        hold(&mut f);
        assert_eq!(f.now(), 5800);
        assert_eq!(f.states, ["active", "releasing", "expiring"]);
        assert!(f.closes > 1);
    }
}
