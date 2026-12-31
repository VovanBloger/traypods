//! Tray updates are opt-out for discovery and always opt-in for installation.
//! There is no periodic service. The existing health timer schedules work.
pub(crate) mod install;
mod manifest;
mod web;
#[cfg(feature = "airpods-bridge")]
mod wizard;

use crate::os::Task;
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

const FIRST: u64 = 60_000;
const RETRY: u64 = 3_600_000;
const DAY: u64 = 24 * RETRY;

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
    Checked(Result<Release, Failure>),
    Downloaded(Result<Vec<u8>, Failure>),
}

pub(crate) struct Updater {
    next: u64,
    manual: bool,
    available: Option<Release>,
    job: Option<Task<Response>>,
    installing: bool,
}

impl Updater {
    pub fn new(now: u64) -> Self {
        Self {
            next: now.saturating_add(FIRST),
            manual: false,
            available: None,
            job: None,
            installing: false,
        }
    }
    pub fn view(&self) -> View {
        if self.installing {
            View::Downloading
        } else if self.job.is_some() {
            View::Checking
        } else if let Some(r) = self.available {
            View::Available(r.version)
        } else {
            View::Idle
        }
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    fn due(&self, now: u64, auto: bool) -> bool {
        auto && self.job.is_none() && now >= self.next
    }
    #[cfg(feature = "airpods-bridge")]
    pub fn wizard(&mut self) -> bool {
        if self.busy() {
            return false;
        }
        self.job = Task::spawn(|| Response::Wizard(wizard::open()));
        self.busy()
    }
    pub fn check(&mut self, manual: bool) -> bool {
        if self.job.is_some() {
            return false;
        }
        self.manual = manual;
        self.job = Task::spawn(|| {
            let feed = web::check().ok_or(Failure::Network);
            Response::Checked(
                feed.and_then(|data| Release::read(&data).ok_or(Failure::Authenticity)),
            )
        });
        self.job.is_some()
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
        self.next = now.saturating_add(if result.is_ok() { DAY } else { RETRY });
        match result {
            Ok(r) if r.newer() => {
                if self.available.is_some_and(|old| old.version > r.version) {
                    return if self.manual {
                        Action::Error(Failure::Authenticity)
                    } else {
                        Action::Quiet
                    };
                }
                let notify =
                    self.manual || self.available.is_none_or(|old| old.version != r.version);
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
        if self.due(now, auto) {
            self.next = now.saturating_add(RETRY);
            self.check(false);
        }
        if !self.job.as_ref().is_some_and(Task::done) {
            return Action::Quiet;
        }
        let result = self.job.take().and_then(|task| task.join(0));
        self.installing = false;
        match result {
            #[cfg(feature = "airpods-bridge")]
            Some(Response::Wizard(result)) => Action::Wizard(result),
            Some(Response::Checked(result)) => self.checked(now, auto, result),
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
        assert!(!u.due(210 + DAY - 1, true));
        assert!(u.due(210 + DAY, true));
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
        assert!(matches!(u.checked(4, false, Ok(next)), Action::Offer(_)));
        assert!(matches!(
            u.checked(5, false, Ok(sample(CURRENT))),
            Action::UpToDate
        ));
        assert!(!u.download());
        assert_eq!(u.view(), View::Idle);
    }
    #[test]
    #[ignore = "verify a signed local release in TRAYPODS_RELEASE, without running it"]
    fn signed_release_files() {
        let path = std::path::PathBuf::from(std::env::var_os("TRAYPODS_RELEASE").unwrap());
        let data = std::fs::read(path.join("TrayPods.update")).unwrap();
        let release = Release::read(&data).expect("publisher signature");
        assert_eq!(release.version.label(), CURRENT);
        assert!(!release.newer());
        let mut bytes = std::fs::read(path.join("TrayPods.exe")).unwrap();
        assert!(release.matches(&bytes));
        bytes[100] ^= 1;
        assert!(!release.matches(&bytes));
    }
}
