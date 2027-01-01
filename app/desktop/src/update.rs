//! Tray updates are opt-out for discovery and always opt-in for installation.
//! There is no periodic service. The existing health timer schedules work.
pub(crate) mod install;
mod manifest;
mod web;
#[cfg(feature = "airpods-bridge")]
mod wizard;

use crate::os::{self, Task};
use alloc::vec::Vec;
pub(crate) use install::{acknowledge, Handoff};
pub(crate) use manifest::hash;
#[cfg(feature = "device-catalog")]
pub(crate) use manifest::unhex;
use manifest::Release;
pub(crate) use manifest::{Version, CURRENT};
#[cfg(not(any(feature = "models-local", test)))]
pub(crate) use web::download_model;
#[cfg(all(feature = "device-catalog", not(any(feature = "models-local", test))))]
pub(crate) use web::download_product;
pub(crate) use web::send_bytes;
pub(crate) use web::send_feed;

const FIRST: u64 = 10_000;
const MINUTE: u64 = 60_000;
const RETRY: u64 = 5 * MINUTE;
const INTERACTIVE: u64 = 15 * MINUTE;
const BACKGROUND: u64 = 180 * MINUTE;
const CACHE: &str = "TrayPods.update.cache";

fn restore(feed: &[u8], installed: &str) -> Option<Release> {
    let installed = Version::parse(installed)?;
    Release::read(feed).filter(|r| r.version > installed)
}

type Check = Result<(Release, Vec<u8>), Failure>;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    #[default]
    Idle,
    Checking,
    Available(Version),
    Downloading,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    Network,
    Authenticity,
    Folder,
}

pub(crate) enum Action {
    #[cfg(feature = "airpods-bridge")]
    Wizard(Result<(), Failure>),
    Quiet,
    UpToDate,
    Offer(Version),
    Error(Failure),
    Switch(Handoff),
}

enum Response {
    #[cfg(feature = "airpods-bridge")]
    Wizard(Result<(), Failure>),
    Downloaded(Result<Vec<u8>, Failure>),
}

pub(crate) struct Updater {
    next: u64,
    interactive: u64,
    // A slow background check must never block installation of a verified offer.
    probe: Option<Task<Check>>,
    manual: bool,
    available: Option<Release>,
    job: Option<Task<Response>>,
    installing: bool,
}

impl Updater {
    pub fn new(now: u64) -> Self {
        Self {
            next: now.saturating_add(FIRST),
            interactive: now.saturating_add(INTERACTIVE),
            probe: None,
            manual: false,
            available: None,
            job: None,
            installing: false,
        }
    }
    pub fn restore_cache(&mut self) {
        self.available = os::app_path(CACHE)
            .and_then(|p| os::read_prefix(&p, manifest::MAX_FEED + 1))
            .and_then(|bytes| restore(&bytes, CURRENT));
    }
    pub fn view(&self) -> View {
        if self.installing {
            View::Downloading
        } else if let Some(r) = self.available {
            View::Available(r.version)
        } else if self.busy() {
            View::Checking
        } else {
            View::Idle
        }
    }
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.probe.is_some()
    }
    // Menu / resume are hints. Use the same deadline and in-flight check
    // as the background timer; do not wait for GitHub on the UI thread.
    pub fn refresh_if_stale(&mut self, now: u64, auto: bool) {
        if auto && now >= self.interactive {
            self.next = self.next.min(now);
            self.start_if_due(now, auto);
        }
    }
    fn start_if_due(&mut self, now: u64, auto: bool) {
        if self.due(now, auto) {
            self.schedule(now, false);
            self.check(false);
        }
    }
    fn schedule(&mut self, now: u64, success: bool) {
        self.next = now.saturating_add(if success { BACKGROUND } else { RETRY });
        self.interactive = now.saturating_add(INTERACTIVE);
    }
    fn due(&self, now: u64, auto: bool) -> bool {
        auto && !self.busy() && now >= self.next
    }
    #[cfg(feature = "airpods-bridge")]
    pub fn wizard(&mut self) -> bool {
        if self.job.is_some() {
            return false;
        }
        let language = crate::i18n::wizard_argument();
        self.job = Task::spawn(move || Response::Wizard(wizard::open(&language)));
        self.job.is_some()
    }
    pub fn check(&mut self, manual: bool) -> bool {
        if self.job.is_some() {
            return false;
        }
        if self.probe.is_some() {
            self.manual |= manual;
            return true;
        }
        self.manual = manual;
        self.probe = Task::spawn(|| {
            let bytes = web::check().ok_or(Failure::Network)?;
            let release = Release::read(&bytes).ok_or(Failure::Authenticity)?;
            Ok((release, bytes))
        });
        self.probe.is_some()
    }

    // The only call site is the explicit "Update to ..." menu command.
    pub fn download(&mut self) -> bool {
        if self.job.is_some() {
            return false;
        }
        let Some(r) = self.available.filter(Release::newer) else {
            return false;
        };
        self.job = Task::spawn(move || {
            let file = web::download(r).ok_or(Failure::Network);
            Response::Downloaded(file.and_then(|bytes| {
                if r.matches(&bytes) {
                    Ok(bytes)
                } else {
                    Err(Failure::Authenticity)
                }
            }))
        });
        self.installing = self.job.is_some();
        self.installing
    }
    fn checked(&mut self, now: u64, auto: bool, result: Result<Release, Failure>) -> Action {
        if !self.manual && !auto {
            return Action::Quiet;
        }
        // A stale CDN response must not erase a newer verified release.
        let result = result.and_then(|r| {
            if self.available.is_some_and(|old| {
                old.version > r.version || (old.version == r.version && old != r)
            }) {
                Err(Failure::Authenticity)
            } else {
                Ok(r)
            }
        });
        self.schedule(now, result.is_ok());
        match result {
            Ok(r) if r.newer() => {
                let notify = self.available.is_none_or(|old| old.version != r.version);
                self.available = Some(r);
                if notify {
                    Action::Offer(r.version)
                } else {
                    Action::Quiet
                }
            }
            Ok(_) => {
                self.available = None;
                if self.manual {
                    Action::UpToDate
                } else {
                    Action::Quiet
                }
            }
            Err(failure) if self.manual => Action::Error(failure),
            Err(_) => Action::Quiet,
        }
    }
    pub fn poll(&mut self, now: u64, auto: bool) -> Action {
        self.start_if_due(now, auto);
        // Process the foreground response first. Never switch the release
        // associated with an EXE while the download is running.
        if self.job.is_none() && self.probe.as_ref().is_some_and(Task::done) {
            let result = self
                .probe
                .take()
                .and_then(|p| p.join(0))
                .unwrap_or(Err(Failure::Network));
            let action = self.checked(now, auto, result.as_ref().map(|(r, _)| *r).map_err(|e| *e));
            if let (Action::Offer(_), Ok((_, bytes))) = (&action, result) {
                // Save only the already verified original bytes. An unwritable
                // portable folder must not disable updates in this session.
                if let Ok(text) = core::str::from_utf8(&bytes) {
                    os::atomic_report(CACHE, text);
                }
            }
            return action;
        }
        if !self.job.as_ref().is_some_and(Task::done) {
            return Action::Quiet;
        }
        let result = self.job.take().and_then(|task| task.join(0));
        self.installing = false;
        match result {
            #[cfg(feature = "airpods-bridge")]
            Some(Response::Wizard(result)) => Action::Wizard(result),
            Some(Response::Downloaded(Ok(bytes))) => {
                if let Some(swap) = self.available.and_then(|r| Handoff::replace(r, &bytes)) {
                    Action::Switch(swap)
                } else {
                    Action::Error(Failure::Folder)
                }
            }
            Some(Response::Downloaded(Err(e))) => Action::Error(e),
            None => Action::Error(Failure::Network),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(version: &str) -> Release {
        Release::sample(Version::parse(version).unwrap())
    }
    #[test]
    fn manual_only_ignores_all_automatic_triggers_and_late_results() {
        let mut u = Updater::new(1);
        let deadlines = (u.next, u.interactive);
        for now in [1, deadlines.0, deadlines.1, u64::MAX] {
            u.refresh_if_stale(now, false);
            assert!(matches!(u.poll(now, false), Action::Quiet));
            assert!(!u.busy());
            assert_eq!((u.next, u.interactive), deadlines);
        }
        let newer = sample("65535.0.1");
        assert!(matches!(u.checked(10, false, Ok(newer)), Action::Quiet));
        assert_eq!(u.view(), View::Idle);
        // Reuse an in-flight synthetic response instead of contacting GitHub.
        u.probe = Task::spawn(move || Ok((newer, Vec::new())));
        assert!(u.probe.is_some());
        assert!(u.check(true));
        let (release, _) = u.probe.take().unwrap().join(2000).unwrap().unwrap();
        assert!(matches!(
            u.checked(11, false, Ok(release)),
            Action::Offer(_)
        ));
        assert_eq!(u.view(), View::Available(newer.version));
        assert!(!u.due(u64::MAX, false));
        assert!(u.due(u64::MAX, true));
    }
    #[test]
    fn menu_resume_and_retry_share_one_clock() {
        let mut u = Updater::new(123);
        assert!(!u.due(10122, true));
        assert!(u.due(10123, true));
        u.checked(11000, true, Ok(sample(CURRENT)));
        let later = 11000 + 900_000;
        u.refresh_if_stale(later - 1, true);
        u.refresh_if_stale(later, false);
        assert!(!u.busy());
        assert!(!u.due(11000 + 10_800_000 - 1, true));
        assert!(u.due(11000 + 10_800_000, true));
        // A second resume while a probe is in flight must reuse its result.
        u.probe = Task::spawn(|| Err(Failure::Network));
        assert!(u.busy());
        u.refresh_if_stale(later, true);
        assert_eq!(u.next, later);
        assert!(!u.due(later, true));
        assert!(u.probe.take().unwrap().join(2000).unwrap().is_err());
        u.checked(later, true, Err(Failure::Network));
        u.refresh_if_stale(later + 299_999, true);
        assert!(!u.busy());
        assert!(!u.due(later + 299_999, true));
        assert!(u.due(later + 300_000, true));
    }
    #[test]
    fn cached_offer_survives_failed_checks_and_never_repeats_its_notice() {
        let mut u = Updater::new(0);
        let r = sample("65535.0.2");
        u.available = Some(r);
        u.probe = Task::spawn(|| Err(Failure::Network));
        assert_eq!(u.view(), View::Available(r.version));
        assert!(u.check(true));
        assert!(u.probe.take().unwrap().join(2000).unwrap().is_err());
        assert!(matches!(u.checked(12, true, Ok(r)), Action::Quiet));
        u.manual = false;
        let mut changed = r;
        changed.len += 1;
        for result in [
            Err(Failure::Network),
            Err(Failure::Authenticity),
            Ok(sample("65535.0.1")),
            Ok(changed),
        ] {
            assert!(matches!(u.checked(13, true, result), Action::Quiet));
            assert_eq!(u.available, Some(r));
        }
        assert_eq!(u.view(), View::Available(r.version));
        assert!(matches!(
            u.checked(18, true, Ok(sample("65535.0.3"))),
            Action::Offer(_)
        ));
    }
    #[test]
    fn checks_are_bounded_silent_and_optional() {
        let mut u = Updater::new(10);
        assert_eq!(u.view(), View::Idle);
        assert!(!u.due(10 + FIRST - 1, true));
        assert!(!u.due(u64::MAX, false));
        assert!(u.due(10 + FIRST, true));
        assert!(matches!(
            u.checked(100, true, Err(Failure::Network)),
            Action::Quiet
        ));
        assert!(!u.due(100 + RETRY - 1, true));
        assert!(u.due(100 + RETRY, true));
        assert!(matches!(
            u.checked(200, false, Ok(sample("65535.0.1"))),
            Action::Quiet
        ));
        assert_eq!(u.view(), View::Idle);
        assert!(!u.download());
        assert!(matches!(
            u.checked(210, true, Ok(sample(CURRENT))),
            Action::Quiet
        ));
        assert!(!u.due(210 + BACKGROUND - 1, true));
        assert!(u.due(210 + BACKGROUND, true));
    }
    #[test]
    fn one_offer_per_version_and_manual_feedback_without_downloading() {
        let mut u = Updater::new(0);
        let next = sample("65535.0.1");
        assert!(matches!(u.checked(1, true, Ok(next)), Action::Offer(_)));
        assert_eq!(u.view(), View::Available(next.version));
        assert!(matches!(u.checked(2, true, Ok(next)), Action::Quiet));
        assert!(u.job.is_none());
        u.manual = true;
        assert!(matches!(
            u.checked(3, false, Err(Failure::Network)),
            Action::Error(Failure::Network)
        ));
        assert!(matches!(u.checked(4, false, Ok(next)), Action::Quiet));
        assert!(matches!(
            u.checked(5, false, Ok(sample(CURRENT))),
            Action::Error(Failure::Authenticity)
        ));
        assert_eq!(u.view(), View::Available(next.version));
        let later = sample("65535.0.2");
        assert!(matches!(u.checked(6, true, Ok(later)), Action::Offer(_)));
        assert_eq!(u.view(), View::Available(later.version));
    }
    #[test]
    #[ignore = "verify a signed local release in TRAYPODS_RELEASE, without running it"]
    fn signed_release_files() {
        let path = std::path::PathBuf::from(std::env::var_os("TRAYPODS_RELEASE").unwrap());
        let data = std::fs::read(path.join("TrayPods.update")).unwrap();
        let release = Release::read(&data).expect("publisher signature");
        assert_eq!(release.version.label(), CURRENT);
        assert!(!release.newer());
        assert_eq!(restore(&data, "0.1.19"), Some(release));
        assert_eq!(restore(&data, CURRENT), None);
        let mut altered = data.clone();
        altered[25] ^= 1;
        assert_eq!(restore(&altered, "0.1.19"), None);
        assert_eq!(restore(&data[..data.len() - 1], "0.1.19"), None);
        let mut bytes = std::fs::read(path.join("TrayPods.exe")).unwrap();
        assert!(release.matches(&bytes));
        bytes[100] ^= 1;
        assert!(!release.matches(&bytes));
    }
}
