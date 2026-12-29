//! User selections take precedence over a pending connection. The worker
//! obtains Bluetooth, but only the UI-thread state machine can route sound.
use crate::{
    audio::{self, Devices, System},
    blue::{self, Marks, Problem},
    os::{self, Stop, Task},
};
use alloc::string::String;
const RETRY: [u64; 6] = [350, 1850, 4600, 9400, 15500, 17500];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Login,
    Resume,
}
impl Reason {
    fn name(self) -> &'static str {
        match self {
            Self::Login => "login",
            Self::Resume => "resume",
        }
    }
}
struct Startup {
    why: Reason,
    started: u64,
    start_iso: String,
    due: u64,
    attempts: usize,
    requested: bool,
    selected: Option<u64>,
    stable_at: u64,
    marks: Marks,
    stalled: bool,
    refreshed: bool,
    failure: &'static str,
}
impl Startup {
    fn new(why: Reason, ts: u64) -> Self {
        Self {
            why,
            started: ts,
            start_iso: os::now(),
            due: ts,
            attempts: 0,
            requested: false,
            selected: None,
            stable_at: 0,
            marks: Marks::default(),
            stalled: false,
            refreshed: false,
            failure: "none",
        }
    }
    fn budget(&self, now: u64) -> u64 {
        (self.started + 60000).saturating_sub(now).min(24500)
    }
    fn retry(&mut self, now: u64) -> bool {
        if self.attempts == 0 || self.attempts > RETRY.len() {
            return false;
        }
        let next = if self.selected.is_some() {
            now
        } else {
            now + RETRY[self.attempts - 1]
        };
        if next + 1000 >= self.started + 60000 {
            return false;
        }
        self.due = next;
        self.selected = None;
        true
    }
    fn json(&self, state: &str) -> String {
        let ms = |at: Option<u64>| {
            at.map_or_else(
                || String::from("null"),
                |t| format!("{}", t.saturating_sub(self.started)),
            )
        };
        format!(
            r#"{{"reason":"{}","startTime":"{}","state":"{}","attempts":{},"requested":{},"verifiedMs":{},"profileMs":{},"selectedMs":{},"controlTimeout":{},"controlRefreshed":{},"radioChecked":{},"lastFailure":"{}"}}"#,
            self.why.name(),
            self.start_iso,
            state,
            self.attempts,
            self.requested,
            ms(self.marks.verified),
            ms(self.marks.profile),
            ms(self.selected),
            self.stalled,
            self.refreshed,
            self.marks.radio_ready,
            self.failure
        )
    }
}

type ResultCode = Result<(), Problem>;
pub trait Platform {
    type Work;
    fn snapshot(&self) -> Devices;
    fn current(&self) -> Option<String>;
    fn active(&self) -> bool;
    fn select(&mut self, mini: bool) -> bool;
    fn start(&mut self, automatic: bool, budget: u64) -> Option<Self::Work>;
    fn poll(&mut self, pending: &mut Self::Work) -> Option<(ResultCode, Marks)>;
    fn status(&self, state: &str, json: &str);
}
pub struct Windows {
    pub simulation: Option<Devices>,
}
pub struct Pending {
    stop: Stop,
    task: Option<Task<(ResultCode, Marks)>>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.stop.cancel()
    }
}
impl Platform for Windows {
    type Work = Pending;
    fn snapshot(&self) -> Devices {
        self.simulation.unwrap_or_else(audio::snapshot)
    }
    fn current(&self) -> Option<String> {
        if let Some(d) = self.simulation {
            return Some(
                if d.mini_selected {
                    audio::mini_id()
                } else {
                    audio::vault_id()
                }
                .into(),
            );
        }
        audio::current()
    }
    fn active(&self) -> bool {
        self.simulation
            .map_or_else(audio::connected, |d| d.connected)
    }
    fn select(&mut self, mini: bool) -> bool {
        if let Some(s) = self.simulation.as_mut() {
            s.mini_selected = mini;
            s.phones_selected = !mini;
            return true;
        }
        if mini {
            audio::connected() && audio::choose(&System, audio::mini_id())
        } else {
            audio::vault().is_some_and(|id| audio::choose(&System, &id))
        }
    }
    fn start(&mut self, automatic: bool, budget: u64) -> Option<Pending> {
        let stop = Stop::new(budget)?;
        let abort = stop.clone();
        let demo = self.simulation.is_some();
        let task = Task::spawn(move || {
            let mut marks = Marks::default();
            let result = if demo {
                if abort.sleep(480) {
                    Ok(())
                } else {
                    Err(Problem::Timeout)
                }
            } else {
                blue::ensure(&abort, automatic, &mut marks)
            };
            (result, marks)
        })?;
        Some(Pending {
            stop,
            task: Some(task),
        })
    }
    fn poll(&mut self, p: &mut Pending) -> Option<(ResultCode, Marks)> {
        if p.stop.stopped() {
            return Some((Err(Problem::Timeout), Marks::default()));
        }
        if !p.task.as_ref()?.done() {
            return None;
        }
        let result = p
            .task
            .take()?
            .join(0)
            .unwrap_or((Err(Problem::Failed), Marks::default()));
        if result.0.is_ok() {
            if let Some(d) = self.simulation.as_mut() {
                d.connected = true
            }
        }
        Some(result)
    }
    fn status(&self, _state: &str, json: &str) {
        if self.simulation.is_none() {
            os::atomic_report("bluetooth-status.json", json);
        }
    }
}

pub struct Control<P: Platform> {
    host: P,
    auto: Option<Startup>,
    pending: Option<P::Work>,
    before: Option<String>,
    sleeping: bool,
    last_resume: Option<u64>,
    pub problem: Option<Problem>,
    pub notification: Option<Problem>,
    // Consumed by the multi-device UI only after the audio transaction succeeded.
    pub routed: bool,
}
impl<P: Platform> Control<P> {
    pub fn new(host: P) -> Self {
        Self {
            host,
            auto: None,
            pending: None,
            before: None,
            sleeping: false,
            last_resume: None,
            problem: None,
            notification: None,
            routed: false,
        }
    }
    pub fn connecting(&self) -> bool {
        self.pending.is_some() || self.auto.as_ref().is_some_and(|a| a.selected.is_none())
    }
    pub fn watching(&self) -> bool {
        self.auto.is_some() || self.pending.is_some()
    }
    // An outstanding Bluetooth worker needs frequent polling. Between failed
    // attempts, no progress is possible until Startup::due. The original
    // retry schedule and the separate post-routing checks remain authoritative.
    #[allow(dead_code)]
    pub fn waiting_ms(&self, now: u64) -> Option<u32> {
        let a = self.auto.as_ref()?;
        (self.pending.is_none() && a.selected.is_none() && a.due > now)
            .then(|| (a.due - now).min(u32::MAX as u64) as u32)
    }
    pub fn snapshot(&self) -> Devices {
        self.host.snapshot()
    }
    fn report(&self, value: &str) {
        if let Some(a) = &self.auto {
            self.host.status(value, &a.json(value))
        }
    }
    fn done(&mut self, value: &str) {
        self.report(value);
        self.auto = None
    }
    pub fn cancel(&mut self) {
        self.done("cancelled");
        self.pending = None;
        self.before = None;
        self.problem = None;
        self.notification = None;
        self.routed = false;
    }
    pub fn suspend(&mut self) {
        self.sleeping = true;
        self.cancel()
    }
    pub fn resume(&mut self, now: u64) -> bool {
        self.wake(now, true)
    }
    pub fn wake(&mut self, now: u64, connect: bool) -> bool {
        if !self.sleeping
            && self
                .last_resume
                .is_some_and(|prev| now.saturating_sub(prev) < 30000)
        {
            return false;
        }
        let asleep = self.sleeping;
        self.sleeping = false;
        self.last_resume = Some(now);
        if !asleep && self.watching() {
            return false;
        }
        self.cancel();
        if connect {
            self.auto = Some(Startup::new(Reason::Resume, now));
        }
        true
    }
    pub fn login(&mut self, now: u64) {
        if !self.sleeping && !self.watching() && self.last_resume.is_none() {
            self.auto = Some(Startup::new(Reason::Login, now));
        }
    }
    pub fn headphones(&mut self) {
        if self.sleeping {
            return;
        }
        self.cancel();
        if !self.host.select(false) {
            self.warn(Problem::Phones)
        }
    }
    pub fn speaker(&mut self, now: u64) {
        if self.sleeping || self.pending.is_some() {
            return;
        }
        self.cancel();
        self.before = self.host.current();
        self.attempt(now)
    }
    fn warn(&mut self, p: Problem) {
        self.problem = Some(p);
        self.notification = Some(p)
    }
    fn failed(&mut self, p: Problem, now: u64) {
        if let Some(job) = &mut self.auto {
            job.failure = match p {
                Problem::Pair => "pair",
                Problem::Identity => "identity",
                Problem::Busy => "busy",
                Problem::Blocked => "blocked",
                Problem::Power => "radio",
                Problem::Network => "control",
                Problem::Timeout => "timeout",
                Problem::Failed => "profile_or_route",
                Problem::Phones => "usb",
            };
            if p.retry() && job.retry(now) {
                self.report("waiting");
                return;
            }
            self.done(if p.retry() { "unavailable" } else { "blocked" })
        }
        self.warn(p)
    }
    fn route(&mut self, now: u64) {
        if self.auto.is_none() {
            if let Some(new) = self.host.current() {
                if !new.eq_ignore_ascii_case(audio::mini_id())
                    && self.before.as_deref() != Some(new.as_str())
                {
                    return;
                }
            }
        }
        if !self.host.active() || !self.host.select(true) {
            self.failed(Problem::Failed, now);
            return;
        }
        self.routed = true;
        self.problem = None;
        if let Some(a) = &mut self.auto {
            a.selected = Some(now);
            a.stable_at = (now + 1300).max(a.started + 5500);
            a.due = now;
            self.report("selected")
        }
    }
    fn attempt(&mut self, now: u64) {
        let already = self.host.active();
        let mut budget = 31000;
        if let Some(a) = &mut self.auto {
            budget = a.budget(now);
            if budget == 0 {
                self.done("timeout");
                return;
            }
            a.attempts += 1;
            a.requested |= !already;
            a.marks = Marks::default();
            self.report("connecting");
        }
        if already {
            self.route(now);
            return;
        }
        self.pending = self.host.start(self.auto.is_some(), budget);
        if self.pending.is_none() {
            self.failed(Problem::Failed, now)
        }
    }
    pub fn tick(&mut self, now: u64) {
        if self.sleeping {
            return;
        }
        if let Some(p) = &mut self.pending {
            if let Some((result, marks)) = self.host.poll(p) {
                self.pending = None;
                if let Some(a) = &mut self.auto {
                    a.stalled |= marks.link.stalled;
                    a.refreshed |= marks.link.refreshed;
                    a.marks = marks
                }
                match result {
                    Ok(()) => self.route(now),
                    Err(e) => self.failed(e, now),
                }
            }
            return;
        }
        let Some(a) = &mut self.auto else { return };
        if now < a.due {
            return;
        }
        if a.selected.is_some() {
            if self.host.active() {
                let id = self.host.current();
                let same = id
                    .as_ref()
                    .is_some_and(|x| x.eq_ignore_ascii_case(audio::mini_id()));
                if now < a.stable_at && (id.is_none() || same) {
                    a.due = now + 200;
                    return;
                }
                self.done(if same { "ready" } else { "changed" });
            } else if a.retry(now) {
                self.report("waiting")
            } else {
                self.done("unavailable")
            }
            return;
        }
        self.attempt(now)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;
    use core::cell::RefCell;
    struct Fake {
        connected: bool,
        selected: &'static str,
        status: RefCell<Vec<String>>,
        calls: usize,
        outcome: Option<ResultCode>,
        changes: usize,
    }
    impl Platform for Fake {
        type Work = ();
        fn snapshot(&self) -> Devices {
            Devices::default()
        }
        fn current(&self) -> Option<String> {
            Some(self.selected.into())
        }
        fn active(&self) -> bool {
            self.connected
        }
        fn select(&mut self, m: bool) -> bool {
            self.changes += 1;
            self.selected = if m { audio::mini_id() } else { "usb" };
            true
        }
        fn start(&mut self, _: bool, b: u64) -> Option<()> {
            assert!(b > 0);
            self.calls += 1;
            Some(())
        }
        fn poll(&mut self, _: &mut ()) -> Option<(ResultCode, Marks)> {
            let r = self.outcome?;
            self.connected = r.is_ok();
            Some((r, Marks::default()))
        }
        fn status(&self, state: &str, json: &str) {
            assert!(json.contains(state));
            self.status.borrow_mut().push(state.into())
        }
    }
    fn make(connected: bool) -> Control<Fake> {
        Control::new(Fake {
            connected,
            selected: "usb",
            status: Default::default(),
            calls: 0,
            outcome: Some(Ok(())),
            changes: 0,
        })
    }
    #[test]
    fn warm_login() {
        let mut m = make(true);
        m.login(0);
        m.tick(0);
        assert_eq!(m.host.selected, audio::mini_id());
        assert_eq!(m.host.calls, 0);
        assert!(!m.connecting());
        m.tick(5550);
        assert!(!m.watching());
        assert_eq!(m.host.status.borrow().last().unwrap(), "ready");
    }
    #[test]
    fn driver_flaps_and_recovers() {
        let mut m = make(true);
        m.login(0);
        m.tick(0);
        m.host.connected = false;
        m.tick(200);
        m.tick(230);
        assert!(m.connecting());
        m.tick(250);
        assert_eq!(m.host.calls, 1);
        assert_eq!(m.host.changes, 2);
        m.tick(5600);
        assert!(!m.watching());
    }
    #[test]
    fn never_repeat_after_manual_change() {
        let mut m = make(true);
        m.login(0);
        m.tick(0);
        m.host.selected = "other";
        m.tick(300);
        m.tick(10000);
        assert_eq!(m.host.selected, "other");
        assert_eq!(m.host.changes, 1);
        assert_eq!(m.host.status.borrow().last().unwrap(), "changed");
    }
    #[test]
    fn skip_duplicate_resume_but_accept_new_sleep() {
        let mut m = make(true);
        m.suspend();
        m.tick(20);
        assert_eq!(m.host.changes, 0);
        assert!(m.resume(100));
        m.tick(100);
        assert_eq!(m.host.selected, audio::mini_id());
        m.headphones();
        assert!(!m.resume(230));
        m.tick(300);
        assert_eq!(m.host.selected, "usb");
        m.suspend();
        assert!(m.resume(380));
        m.tick(380);
        assert_eq!(m.host.selected, audio::mini_id());
    }
    #[test]
    fn retry_deadlines_do_not_require_a_35_ms_poll() {
        let mut m = make(false);
        m.host.outcome = Some(Err(Problem::Network));
        m.login(0);
        let mut t = 0;
        m.tick(t);
        for (i, pause) in RETRY.iter().enumerate() {
            assert!(m.connecting());
            assert_eq!(m.waiting_ms(t), None);
            t += 35;
            m.tick(t);
            assert_eq!(m.waiting_ms(t), Some(*pause as u32));
            t += pause;
            m.tick(t - 1);
            assert_eq!(m.host.calls as usize, i + 1);
            assert_eq!(m.waiting_ms(t - 1), Some(1));
            assert_eq!(m.waiting_ms(t), None);
            m.tick(t);
        }
        m.tick(t + 35);
        assert!(!m.watching());
        assert_eq!(m.host.calls, 7);
        assert_eq!(m.host.changes, 0);
    }
    #[test]
    fn rapid_recovery_and_cancel_between_retries() {
        for i in 0..100 {
            let mut m = make(false);
            let start = 5_000 * i;
            m.suspend();
            assert!(m.resume(start));
            m.host.outcome = Some(Err(Problem::Timeout));
            m.tick(start);
            m.tick(start + 35);
            assert_eq!(m.waiting_ms(start + 35), Some(350));
            m.host.connected = true;
            assert!(!m.resume(start + 75));
            if i % 2 == 0 {
                m.headphones();
                assert_eq!(m.waiting_ms(start + 100), None);
            }
            m.tick(start + 385);
            assert_eq!(m.host.calls, 1);
            assert_eq!(
                m.host.selected,
                if i % 2 == 0 { "usb" } else { audio::mini_id() }
            );
        }
    }
    #[test]
    fn retry_limits() {
        let mut m = make(false);
        m.host.outcome = Some(Err(Problem::Network));
        m.login(0);
        for t in (0..70000).step_by(25) {
            m.tick(t)
        }
        assert_eq!(m.host.calls, 7);
        assert!(!m.watching());
        assert_eq!(m.host.changes, 0);
        let mut a = Startup::new(Reason::Login, 1000);
        a.attempts = 1;
        assert_eq!(a.budget(60000), 1000);
        assert_eq!(a.budget(61000), 0);
        assert!(!a.retry(60000));
    }
    #[test]
    fn blocked_never_retries() {
        for p in [Problem::Busy, Problem::Blocked, Problem::Identity] {
            let mut m = make(false);
            m.host.outcome = Some(Err(p));
            m.login(0);
            m.tick(0);
            m.tick(15);
            m.tick(6000);
            assert_eq!(m.problem, Some(p));
            assert_eq!(m.host.calls, 1);
            assert_eq!(m.host.changes, 0)
        }
    }
    #[test]
    fn cancel_pending() {
        for mode in 0..4 {
            let mut m = make(false);
            m.speaker(1);
            assert!(m.connecting());
            m.speaker(2);
            assert_eq!(m.host.calls, 1);
            match mode {
                0 => m.cancel(),
                1 => m.headphones(),
                2 => m.suspend(),
                _ => m.host.selected = "other",
            }
            m.tick(2000);
            assert_ne!(m.host.selected, audio::mini_id());
            assert!(!m.connecting())
        }
    }
    #[test]
    fn explicit_selection() {
        let mut m = make(false);
        m.speaker(100);
        m.tick(200);
        assert_eq!(m.host.selected, audio::mini_id());
        m.headphones();
        assert!(m.host.connected);
        m.speaker(300);
        assert_eq!(m.host.calls, 1);
        assert_eq!(m.host.selected, audio::mini_id());
    }
    #[test]
    fn preconnected_then_failed_lan() {
        let mut m = make(false);
        m.login(2);
        m.tick(2);
        m.host.outcome = Some(Err(Problem::Network));
        m.tick(15);
        assert_eq!(m.notification, None);
        m.tick(355);
        assert_eq!(m.host.calls, 1);
        m.host.outcome = Some(Ok(()));
        m.tick(365);
        m.tick(375);
        assert_eq!(m.host.selected, audio::mini_id());
        assert!(m
            .auto
            .as_ref()
            .unwrap()
            .json("selected")
            .contains("\"selectedMs\":373"));
    }
}
