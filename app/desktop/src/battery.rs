//! Apple manufacturer data (0x004c) contains a public, coarse charge
//! estimate. Consume only the fixed status prefix. No addresses or opaque
//! payload bytes are retained. A BLE report never identifies an owner.
use super::devices::Device;
use alloc::vec::Vec;

use super::models::{beats, AirPods, Appearance};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    pub pid: u16,
    pub color: u8,
    pub level: Option<u8>,
    pub case: Option<u8>,
    pub open: bool,
    pub rssi: i16,
}
fn tens(n: u8) -> Option<u8> {
    if n <= 10 {
        Some(n * 10)
    } else {
        None
    }
}
pub fn from_public_prefix(data: &[u8], rssi: i16) -> Option<Sample> {
    // 07 19 01, little-endian product id, status, two battery fields, lid, color.
    if data.len() != 27
        || data[..3] != [7, 25, 1]
        || data[4] != 0x20
        || !(-110..=-1).contains(&rssi)
    {
        return None;
    }
    let pid = u16::from_le_bytes([data[3], data[4]]);
    if beats(pid).is_some() {
        // Presence only. Prefer a battery reading supplied by Windows.
        return Some(Sample {
            pid,
            rssi,
            color: 0xff,
            level: None,
            case: None,
            open: false,
        });
    }
    let a = tens(data[6] >> 4);
    let b = tens(data[6] & 15);
    let max = AirPods::from_pid(pid)?.over_ear();
    let level = match (a, b) {
        // Single-unit Max can mark the unused side as 0 instead of 0xf.
        // If both sides are non-zero and disagree, do not guess.
        (Some(a), Some(b)) if max && (a == 0 || b == 0) => Some(a.max(b)),
        (Some(a), Some(b)) if max && a != b => None,
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    Some(Sample {
        pid,
        color: data[9],
        level,
        case: if max { None } else { tens(data[7] & 15) },
        // Max uses a short wake burst (observed 0x06 -> 0x87 -> 0x07).
        // Its ordinary counter is not the earbuds' clamshell indicator.
        open: if max {
            data[8] & 0x80 != 0
        } else if pid == 0x2027 {
            data[5] & 0x44 != 0 && data[8] & 8 == 0
        } else {
            data[8] & 8 != 0
        },
        rssi,
    })
}
pub fn match_device(devices: &[Device], pid: u16) -> Option<usize> {
    let mut it = devices
        .iter()
        .enumerate()
        .filter(|(_, d)| d.apple == Some(pid));
    let (first, _) = it.next()?;
    it.next().is_none().then_some(first)
}
#[derive(Default)]
struct Record {
    pid: u16,
    paint_candidate: Option<(u8, u64)>,
    paint: Option<(u8, u64)>,
    last: u64,
    nearby: u64,
    candidate_at: u64,
    first: u64,
    seen: u8,
    open: bool,
    announced: bool,
    approach: Proximity,
    candidate: Option<(u8, Option<u8>)>,
    repeats: u8,
    charge: Option<(u8, Option<u8>, u64)>,
    closed_since: Option<u64>,
    last_popup: Option<u64>,
}
// Max does not always repeat the wake burst when the Smart Case moves.
// Use a Schmitt trigger with minimum dwell time. An isolated RSSI spike or
// a device that stays next to the computer cannot repeatedly announce.
#[derive(Default)]
struct Proximity {
    near: bool,
    count: u8,
    first: u64,
    last: u64,
    far: Option<u64>,
}
impl Proximity {
    fn approach(&mut self, rssi: i16, threshold: i16, now: u64) -> bool {
        let near = threshold.saturating_add(11).clamp(-51, -37);
        let gap = now.saturating_sub(self.last);
        if gap > 45_000 {
            *self = Self::default()
        }
        self.last = now;
        if rssi <= near - 9 {
            self.count = 0;
            if now.saturating_sub(*self.far.get_or_insert(now)) >= 12_000 {
                self.near = false
            }
            return false;
        }
        self.far = None;
        if self.near {
            return false;
        }
        if gap > 3800 || now.saturating_sub(self.first) > 6100 {
            self.count = 0
        }
        if rssi < near {
            return false;
        }
        if self.count == 0 {
            self.first = now
        }
        self.count = self.count.saturating_add(1);
        if self.count >= 3 && now.saturating_sub(self.first) >= 420 {
            self.near = true;
            return true;
        }
        false
    }
}
#[derive(Default)]
pub struct Presence(Vec<Record>);
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum Charge {
    System(u8),
    Estimate(u8, Option<u8>),
}
impl Presence {
    pub fn forget(&mut self) {
        self.0.clear()
    }
    // Called only for a single, paired matching model. Two valid observations
    // for battery, three for an approach. Weak reports cannot re-arm a popup.
    pub fn update(&mut self, s: Sample, ms: u64, threshold: i16) -> bool {
        if s.rssi < threshold.saturating_sub(8) {
            return false;
        }
        let i = self
            .0
            .iter()
            .position(|a| a.pid == s.pid)
            .unwrap_or_else(|| {
                self.0.push(Record {
                    pid: s.pid,
                    ..Default::default()
                });
                self.0.len() - 1
            });
        let r = &mut self.0[i];
        // Signals on the edge of the range may maintain a charge estimate.
        // They do not count towards an approach or trigger a selection.
        if ms.saturating_sub(r.nearby) > 45_000 {
            r.announced = false;
        }
        let separated = ms.saturating_sub(r.nearby) > 4200;
        r.nearby = ms;
        if let Some(level) = s.level {
            let v = Some((level, s.case));
            if !separated && r.candidate == v && r.repeats > 0 {
                if ms.saturating_sub(r.candidate_at) >= 65 {
                    r.repeats = r.repeats.saturating_add(1);
                    r.charge = Some((level, s.case, ms));
                }
            } else {
                r.candidate = v;
                r.repeats = 1;
                r.candidate_at = ms;
            }
        } else {
            r.repeats = 0;
        }
        let max = AirPods::from_pid(s.pid).is_some_and(AirPods::over_ear);
        if max && s.rssi >= threshold {
            // Separate consensus: a missing battery value must not make a
            // previously identified pair change finish, or restart the card.
            match r.paint_candidate {
                Some((code, at)) if code == s.color && ms.saturating_sub(at) < 6000 => {
                    if ms.saturating_sub(at) >= 65 {
                        r.paint = Some((s.color, ms));
                    }
                }
                _ => r.paint_candidate = Some((s.color, ms)),
            }
        }
        let approached =
            (max || beats(s.pid).is_some()) && r.approach.approach(s.rssi, threshold, ms);
        if s.rssi < threshold {
            return false;
        }
        let gap = ms.saturating_sub(r.last);
        if gap > 2300 || s.open != r.open || r.seen == 0 {
            r.seen = 0;
            r.first = ms;
            r.open = s.open;
            r.closed_since = None;
        }
        r.last = ms;
        r.seen = r.seen.saturating_add(1);
        if !s.open {
            if ms.saturating_sub(*r.closed_since.get_or_insert(ms)) >= 1900 && r.seen >= 2 {
                r.announced = false;
            }
            if approached
                && r.last_popup
                    .is_none_or(|last| ms.saturating_sub(last) >= 12_000)
            {
                r.last_popup = Some(ms);
                return true;
            }
            return false;
        }
        r.closed_since = None;
        if r.announced
            || r.seen < 3
            || ms - r.first < 65
            || r.last_popup
                .is_some_and(|last| ms.saturating_sub(last) < 12_000)
        {
            return false;
        }
        r.announced = true;
        if max {
            r.approach.near = true
        }
        r.last_popup = Some(ms);
        true
    }
    pub fn appearance(&self, pid: u16, now: u64) -> Appearance {
        let color = self
            .0
            .iter()
            .find(|r| r.pid == pid)
            .and_then(|r| r.paint)
            .filter(|(_, t)| now.saturating_sub(*t) < 45_000)
            .map(|(code, _)| code);
        AirPods::from_pid(pid)
            .map(|m| m.appearance(color))
            .unwrap_or_default()
    }
    pub fn charge(&self, device: &Device, now: u64) -> Option<Charge> {
        if let Some(p) = device.battery.filter(|v| device.active && *v <= 100) {
            return Some(Charge::System(p));
        }
        let pid = device.apple?;
        let (level, case, at) = self.0.iter().find(|x| x.pid == pid)?.charge?;
        (now.saturating_sub(at) < 30_000).then_some(Charge::Estimate(level, case))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Sample {
        Sample {
            pid: 0x200a,
            color: 0,
            open: true,
            rssi: -43,
            level: Some(70),
            case: None,
        }
    }
    fn dev() -> Device {
        Device {
            id: "a".into(),
            name: "AirPods Max".into(),
            kind: crate::devices::Kind::Max,
            active: false,
            bluetooth: true,
            apple: Some(0x200a),
            auxiliary: false,
            battery: None,
        }
    }
    #[test]
    fn observed_space_gray_does_not_depend_on_battery() {
        let mut p = [0u8; 27];
        p[..10].copy_from_slice(&[7, 25, 1, 10, 32, 2, 0x09, 0x80, 0, 0x0f]);
        let mut tracker = Presence::default();
        let s = from_public_prefix(&p, -48).unwrap();
        assert_eq!(s.color, 0x0f);
        assert_eq!(s.level, Some(90));
        tracker.update(s, 1100, -55);
        tracker.update(s, 1120, -55);
        assert_eq!(tracker.appearance(0x200a, 1120), Appearance::Neutral);
        tracker.update(Sample { level: None, ..s }, 2410, -55);
        assert_eq!(tracker.appearance(0x200a, 2410), Appearance::SpaceGray);
        tracker.update(Sample { color: 3, ..s }, 2600, -55);
        tracker.update(
            Sample {
                color: 3,
                rssi: -62,
                ..s
            },
            2800,
            -55,
        );
        assert_eq!(tracker.appearance(0x200a, 2900), Appearance::SpaceGray);
        tracker.update(Sample { color: 3, ..s }, 3500, -55);
        assert_eq!(tracker.appearance(0x200a, 3500), Appearance::SkyBlue);
        assert_eq!(tracker.appearance(0x200a, 49000), Appearance::Neutral);
        assert_eq!(tracker.appearance(0x2002, 49000), Appearance::LongStem);
        tracker.forget();
        assert_eq!(tracker.appearance(0x200a, 3500), Appearance::Neutral);
    }
    #[test]
    fn max_search_radius_requires_confirmed_awake_or_nearby_signals() {
        for (threshold, close) in [(-48, -37), (-55, -44), (-65, -51)] {
            for (open, limit) in [(true, threshold), (false, close)] {
                let alerts = |rssi| {
                    let mut tracker = Presence::default();
                    let s = Sample {
                        open,
                        rssi,
                        ..sample()
                    };
                    (0..=36u64)
                        .map(|n| 10_000 + n * 500)
                        .filter(|&t| tracker.update(s, t, threshold))
                        .collect::<Vec<_>>()
                };
                assert_eq!(alerts(limit), vec![11_000]);
                assert!(alerts(limit - 1).is_empty());
            }
        }
    }
    #[test]
    fn max_approach_without_wake_and_stays_near() {
        let mut p = Presence::default();
        let s = Sample {
            open: false,
            ..sample()
        };
        let mut events = vec![];
        for t in 0..260u64 {
            let rssi = match t {
                0..=33 | 110..=118 | 180..=200 => -56,
                34 | 35 | 36 | 37 | 38 => -47,
                90..=91 => -70,
                _ => -39,
            };
            if p.update(Sample { rssi, ..s }, t * 1000, -55) {
                events.push(t)
            }
        }
        assert_eq!(events, [41, 203]);
        // A nearby pair of buds with a closed case is never a Max.
        for t in 0..50 {
            assert!(!p.update(
                Sample {
                    pid: 0x2014,
                    rssi: -30,
                    ..s
                },
                t * 1000,
                -55
            ))
        }
    }
    #[test]
    fn observed_max_wake_has_one_announcement() {
        let mut p = [0u8; 27];
        p[..9].copy_from_slice(&[7, 25, 1, 10, 32, 2, 0x09, 0x80, 6]);
        let mut presence = Presence::default();
        let mut events = vec![];
        for (ms, lid, rssi) in (0..40u64)
            .map(|i| (i * 1000, 0x06, -54))
            .chain((0..58).map(|i| (40000 + i * 165, 0x87, -37)))
            .chain((0..50).map(|i| (50200 + i * 1000, 0x07, -38)))
            .chain((0..60).map(|i| (102000 + i * 1000, 0x08, -53)))
        {
            p[8] = lid;
            let s = from_public_prefix(&p, rssi).unwrap();
            if presence.update(s, ms, -55) {
                events.push(ms)
            }
        }
        assert_eq!(events, [40330]);
        p[3] = 0x27;
        p[5] = 0x44;
        p[8] = 0x32;
        assert!(from_public_prefix(&p, -41).unwrap().open);
        p[8] = 0x3a;
        assert!(!from_public_prefix(&p, -41).unwrap().open);
    }
    #[test]
    fn max_single_battery_examples() {
        let mut p = [0u8; 27];
        p[..9].copy_from_slice(&[7, 25, 1, 10, 32, 2, 0x09, 0x80, 0x06]);
        let mut presence = Presence::default();
        for ms in 0..109u64 {
            let s = from_public_prefix(&p, -51).unwrap();
            assert_eq!(s.level, Some(90));
            assert!(!s.open);
            assert_eq!(s.case, None);
            assert!(!presence.update(s, ms * 1200, -55));
        }
        assert_eq!(
            presence.charge(&dev(), 130_000),
            Some(Charge::Estimate(90, None))
        );
        for val in [0x90, 0x9f, 0xf9] {
            p[6] = val;
            assert_eq!(from_public_prefix(&p, -51).unwrap().level, Some(90))
        }
        p[3] = 0x14;
        p[6] = 0x09;
        assert_eq!(from_public_prefix(&p, -51).unwrap().level, Some(0));
        p[3] = 0x55;
        assert!(from_public_prefix(&p, -51).is_none());
    }
    #[test]
    fn beats_proximity_never_fabricates_a_charge_or_a_lid_event() {
        let mut p = Presence::default();
        let mut pkt = [0u8; 27];
        pkt[..10].copy_from_slice(&[7, 25, 1, 0x1d, 0x20, 0x44, 0x84, 0x79, 0x88, 0x12]);
        let s = from_public_prefix(&pkt, -36).unwrap();
        assert_eq!((s.level, s.case, s.open), (None, None, false));
        assert!(!p.update(s, 1000, -55));
        assert!(!p.update(s, 1300, -55));
        assert!(p.update(s, 1600, -55));
        for ms in (1900..40_000).step_by(300) {
            assert!(!p.update(s, ms, -55));
        }
        let mut d = dev();
        d.apple = Some(s.pid);
        d.battery = Some(78);
        assert_eq!(p.charge(&d, 40000), None);
        d.active = true;
        assert_eq!(p.charge(&d, 40000), Some(Charge::System(78)));
        d.battery = None;
        assert_eq!(p.charge(&d, 40000), None);
    }
    #[test]
    fn voluntary_public_bytes() {
        let mut pkt = [0u8; 27];
        pkt[..9].copy_from_slice(&[7, 25, 1, 10, 32, 16, 0xf7, 0xff, 0x80]);
        assert_eq!(from_public_prefix(&pkt, -43), Some(sample()));
        pkt[6] = 0x7f;
        assert_eq!(from_public_prefix(&pkt, -43), Some(sample()));
        pkt[6] = 0xf0;
        assert_eq!(from_public_prefix(&pkt, -43).unwrap().level, Some(0));
        for x in [0xff, 0xbc, 0x21] {
            pkt[6] = x;
            assert_eq!(from_public_prefix(&pkt, -43).unwrap().level, None)
        }
        pkt[3] = 0x14;
        pkt[6] = 0x67;
        pkt[7] = 0x75;
        let buds = from_public_prefix(&pkt, -39).unwrap();
        assert_eq!(
            (buds.pid, buds.level, buds.case),
            (0x2014, Some(60), Some(50))
        );
        assert!(from_public_prefix(&pkt[..8], -45).is_none());
        pkt[2] = 0;
        assert!(from_public_prefix(&pkt, -45).is_none());
    }
    #[test]
    fn rejects_lone_reports_and_hidden_or_ambiguous_devices() {
        let mut p = Presence::default();
        let s = sample();
        assert_eq!(match_device(&[dev(), dev()], s.pid), None);
        assert_eq!(match_device(&[dev()], 0x2014), None);
        for ms in [0, 200, 400] {
            assert!(!p.update(Sample { rssi: -90, ..s }, ms, -60))
        }
        assert!(!p.update(s, 500, -60));
        assert_eq!(p.charge(&dev(), 510), None);
        assert!(!p.update(s, 700, -60));
        assert_eq!(p.charge(&dev(), 710), Some(Charge::Estimate(70, None)));
        assert!(p.update(s, 820, -60));
        assert_eq!(p.charge(&dev(), 31000), None);
    }
    #[test]
    fn battery_priority_and_staleness() {
        let mut d = dev();
        d.battery = Some(94);
        let mut p = Presence::default();
        assert_eq!(p.charge(&d, 0), None);
        p.update(sample(), 25, -56);
        p.update(sample(), 350, -56);
        d.active = true;
        assert_eq!(p.charge(&d, 450), Some(Charge::System(94)));
        d.battery = None;
        p.update(
            Sample {
                level: Some(0),
                ..sample()
            },
            600,
            -56,
        );
        assert_eq!(p.charge(&d, 700), Some(Charge::Estimate(70, None)));
        p.forget();
        assert_eq!(p.charge(&d, 701), None);
    }
    #[test]
    fn near_threshold_updates_only_battery() {
        let mut p = Presence::default();
        let s = sample();
        let weak = Sample { rssi: -59, ..s };
        for t in [10, 11, 20] {
            assert!(!p.update(weak, t, -55))
        }
        assert_eq!(p.charge(&dev(), 30), None);
        for t in 1..10 {
            assert!(!p.update(weak, t * 1000, -55))
        }
        assert_eq!(p.charge(&dev(), 9500), Some(Charge::Estimate(70, None)));
        for t in [10100, 10300] {
            assert!(!p.update(s, t, -55))
        }
        assert!(p.update(s, 10600, -55));
        for t in 11..65 {
            assert!(!p.update(weak, t * 1000, -55))
        }
        for t in 650..690 {
            assert!(!p.update(s, t * 100, -55))
        }
    }
    #[test]
    fn one_card_per_episode() {
        let mut p = Presence::default();
        let s = sample();
        assert_eq!((0..200).filter(|n| p.update(s, n * 100, -60)).count(), 1);
        for ms in [20100, 20300, 22100] {
            assert!(!p.update(Sample { open: false, ..s }, ms, -60))
        }
        assert_eq!((230..250).filter(|n| p.update(s, n * 100, -60)).count(), 1);
        assert_eq!((900..930).filter(|n| p.update(s, n * 100, -60)).count(), 1);
    }
}
