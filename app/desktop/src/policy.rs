//! Device arrival and selection are separate events. A single physical episode
//! can generate many announcements from both BLE and Windows.
use crate::{devices::Device, prefs::Settings};
use alloc::{string::String, vec::Vec};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Ignore,
    Display,
    Choose,
    Connect,
}

#[derive(Default)]
pub struct Policy {
    silent_until: u64,
    manual_until: u64,
    recent: Vec<(String, u64)>,
}
impl Policy {
    pub fn settle(&mut self, now: u64, delay: u64) {
        self.silent_until = now + delay;
        self.recent.clear();
    }
    pub fn manual(&mut self, now: u64) {
        self.manual_until = now + 12_000
    }
    pub fn remember(&mut self, id: &str, now: u64) {
        self.recent.retain(|(d, t)| d != id && *t > now);
        self.recent.push((id.into(), now + 12_000));
    }
    // A switch in the system picker between available devices has no
    // arrival event. Only present it. Never route or reconnect from here.
    pub fn show_switch(&self, devices: &[Device], old: &str, new: &str, now: u64) -> bool {
        old != new
            && !old.is_empty()
            && !new.is_empty()
            && now >= self.silent_until
            && devices.iter().any(|d| d.id == old && d.active)
            && devices
                .iter()
                .any(|d| d.id == new && d.active && !d.auxiliary)
    }
    pub fn decide(
        &mut self,
        d: &Device,
        p: &Settings,
        current: &str,
        now: u64,
        ble: bool,
        occupied: bool,
    ) -> Decision {
        if occupied
            || now < self.silent_until
            || self.recent.iter().any(|(id, t)| *t > now && *id == d.id)
        {
            return Decision::Ignore;
        }
        if !d.active && (!ble || !d.bluetooth || d.apple.is_none()) {
            return Decision::Ignore;
        }
        // Do not reclaim the output on hearing a beacon from an already
        // active device. It could be sitting next to a different selected one.
        if ble && d.active {
            return Decision::Ignore;
        }
        self.remember(&d.id, now);
        // A strong Beats advertisement alone does not imply that its wearer
        // opened a case or wants to disconnect from another source.
        let passive_beats = ble && d.apple.and_then(crate::models::beats).is_some();
        if passive_beats || now < self.manual_until || !p.wants(d) || d.id == current {
            return Decision::Display;
        }
        if d.active {
            Decision::Choose
        } else {
            Decision::Connect
        }
    }
}
pub fn arrival<'a>(
    previous: &[Device],
    next: &'a [Device],
    current: &str,
    settings: &Settings,
) -> Option<&'a Device> {
    // A single USB device can expose multiple outputs at once. Never fall
    // back to an arbitrary disconnected renderer.
    next.iter()
        .filter(|d| d.active && !previous.iter().any(|old| old.active && old.id == d.id))
        .min_by_key(|d| (d.auxiliary, d.id != current, !settings.wants(d)))
}
#[derive(PartialEq, Eq, Debug)]
pub enum Progress {
    Wait,
    Cancel,
    Ready,
    Timeout,
}
pub struct Request {
    pub target: String,
    pub previous: String,
    pub until: u64,
}
impl Request {
    pub fn poll(&self, current: &str, active: bool, now: u64) -> Progress {
        if !current.is_empty() && current != self.previous && current != self.target {
            Progress::Cancel
        } else if now >= self.until {
            Progress::Timeout
        } else if active {
            Progress::Ready
        } else {
            Progress::Wait
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::Kind;
    fn max() -> Device {
        Device {
            id: "a".into(),
            name: "AirPods Max".into(),
            kind: Kind::Max,
            active: false,
            apple: Some(0x200a),
            bluetooth: true,
            battery: None,
            auxiliary: false,
        }
    }
    #[test]
    fn present_external_changes_once_without_routing() {
        let mut policy = Policy::default();
        let mut vault = max();
        vault.kind = Kind::Phones;
        vault.active = true;
        vault.id = "vault".into();
        let mut mini = vault.clone();
        mini.kind = Kind::Mini;
        mini.id = "mini".into();
        let mut tower = vault.clone();
        tower.kind = Kind::Tower;
        tower.id = "tower".into();
        let mut ds = [vault, mini, tower];
        let mut previous = "vault";
        let mut hits = vec![];
        for id in ["mini", "mini", "mini", "tower", "tower", "vault", "vault"] {
            if policy.show_switch(&ds, previous, id, 1800) {
                hits.push(id)
            }
            previous = id;
        }
        assert_eq!(hits, ["mini", "tower", "vault"]);
        assert!(!policy.show_switch(&ds, "", "mini", 1800));
        ds[1].active = false;
        assert!(!policy.show_switch(&ds, "mini", "vault", 1800));
        ds[2].auxiliary = true;
        assert!(!policy.show_switch(&ds, "vault", "tower", 1800));
        ds[2].auxiliary = false;
        policy.settle(2000, 8000);
        assert!(!policy.show_switch(&ds, "tower", "vault", 9000));
        assert!(policy.show_switch(&ds, "tower", "vault", 10000));
    }
    #[test]
    fn beats_nearby_is_passive_and_auto_off_keeps_the_output() {
        let mut d = max();
        d.apple = Some(0x201d);
        d.kind = Kind::Buds;
        let mut settings = Settings::default();
        settings.discover(core::slice::from_ref(&d));
        assert_eq!(
            Policy::default().decide(&d, &settings, "b", 4000, true, false),
            Decision::Display
        );
        settings.automatic = false;
        d.active = true;
        assert_eq!(
            Policy::default().decide(&d, &settings, "b", 5000, false, false),
            Decision::Display
        );
    }
    #[test]
    fn beacon_then_endpoint_one_episode() {
        let mut policy = Policy::default();
        let mut p = Settings::default();
        let mut d = max();
        p.discover(&[d.clone()]);
        assert_eq!(
            policy.decide(&d, &p, "b", 2000, true, false),
            Decision::Connect
        );
        d.active = true;
        for i in [3200, 3700, 8200, 13999] {
            assert_eq!(
                policy.decide(&d, &p, "b", i, false, false),
                Decision::Ignore
            )
        }
        assert_eq!(
            policy.decide(&d, &p, "b", 14000, true, false),
            Decision::Ignore
        );
        assert_eq!(
            policy.decide(&d, &p, "b", 15500, false, false),
            Decision::Choose
        );
    }
    #[test]
    fn manual_selection_has_priority() {
        let mut policy = Policy::default();
        let mut p = Settings::default();
        let mut d = max();
        p.discover(&[d.clone()]);
        policy.settle(1000, 6000);
        assert_eq!(
            policy.decide(&d, &p, "b", 6200, true, false),
            Decision::Ignore
        );
        policy.manual(6900);
        assert_eq!(
            policy.decide(&d, &p, "b", 7400, true, false),
            Decision::Display
        );
        assert_eq!(
            policy.decide(&d, &p, "b", 27000, true, true),
            Decision::Ignore
        );
        p.automatic = false;
        d.active = true;
        assert_eq!(
            policy.decide(&d, &p, "b", 28000, false, false),
            Decision::Display
        );
    }
    #[test]
    fn request_never_overrides_third_output() {
        let q = Request {
            target: "a".into(),
            previous: "b".into(),
            until: 8000,
        };
        assert_eq!(q.poll("b", false, 1), Progress::Wait);
        assert_eq!(q.poll("a", true, 1), Progress::Ready);
        assert_eq!(q.poll("c", true, 2), Progress::Cancel);
        assert_eq!(q.poll("b", false, 8000), Progress::Timeout)
    }
    #[test]
    fn only_new_outputs() {
        let mut d = max();
        let old = [d.clone()];
        d.active = true;
        let list = [d];
        let p = Settings::default();
        assert!(arrival(&old, &list, "a", &p).is_some());
        assert!(arrival(&list, &list, "a", &p).is_none())
    }
}
