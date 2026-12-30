//! Render devices only. Disconnected endpoints are useful for individual
//! shortcuts, but never count as candidates when cycling active outputs.
use crate::{
    audio::{self, Endpoint, System},
    com::{invoke, Object, Raw},
    models::{beats, AirPods, BeatsStyle},
    os::{text, wide},
};
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use core::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::DEVPROPKEY;
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, Properties::*},
        System::Registry::*,
    },
};

pub use crate::kind::Kind;
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub active: bool,
    pub bluetooth: bool,
    pub apple: Option<u16>,
    pub auxiliary: bool,
    pub battery: Option<u8>,
}
impl Device {
    pub fn vault_white(&self) -> bool {
        #[cfg(feature = "mini2")]
        if self.id.eq_ignore_ascii_case(audio::vault_id()) {
            return true;
        }
        self.name.to_ascii_lowercase().contains("vault white")
    }

    // This is the monitor output on a USB mic. Do not match the brand alone
    // (FIFINE also makes headsets) or rely on one exact number of spaces.
    pub fn fifine(&self) -> bool {
        if self.kind != Kind::Speaker || self.bluetooth || self.apple.is_some() {
            return false;
        }
        let mut words = self.name.split_ascii_whitespace();
        let first = words.next().unwrap_or_default();
        let brand = if first
            .strip_suffix('-')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        {
            words.next().unwrap_or_default()
        } else {
            first
        };
        if !brand.eq_ignore_ascii_case("fifine") {
            return false;
        }
        let mut part = words.next().unwrap_or_default();
        if part.eq_ignore_ascii_case("usb") {
            part = words.next().unwrap_or_default();
        }
        part.eq_ignore_ascii_case("microphone") && words.next().is_none()
    }

    pub fn selectable(&self) -> bool {
        self.active || self.bluetooth
    }
    // Only the large card has room for the optional Bluetooth nickname.
    // Leave the compact tray/volume title and any model identification intact.
    pub fn card_name(&self) -> &str {
        let short = self.short_name();
        if (self.kind == Kind::Max || self.apple.is_some())
            && self.name.starts_with(short)
            && self.name[short.len()..].starts_with(" (")
            && self.name.ends_with(')')
        {
            &self.name
        } else {
            short
        }
    }
    pub fn short_name(&self) -> &str {
        if let Some(model) = self.apple.and_then(AirPods::from_pid) {
            model.name()
        } else if let Some((name, _)) = self.apple.and_then(beats) {
            name
        } else if self.kind == Kind::Mini {
            "Станция Мини 2"
        } else if self.kind == Kind::Tower {
            "Станция Макс"
        } else if self.fifine() && self.name.split_ascii_whitespace().count() == 2 {
            "FIFINE Microphone"
        } else {
            &self.name
        }
    }
}
fn field(id: &str, n: &str) -> String {
    audio::property(id, n, RRF_RT_REG_SZ)
        .map(|x| text(&x))
        .unwrap_or_default()
}
pub(crate) fn node_id(id: &str) -> String {
    let p = field(id, "{b3f8fa53-0004-438e-9003-51a46e139bfc},2");
    p.strip_prefix("{1}.").unwrap_or(&p).to_string()
}
pub fn apple_pid(path: &str) -> Option<u16> {
    if !audio::stereo(path) {
        return None;
    }
    let node = path.to_ascii_uppercase();
    let code = node.split_once("_VID&0001004C_PID&")?.1;
    let id = code.get(..4)?;
    if !matches!(code.as_bytes().get(4), None | Some(b'\\' | b'_')) {
        return None;
    }
    let p = u16::from_str_radix(id, 16).ok()?;
    (AirPods::from_pid(p).is_some() || beats(p).is_some()).then_some(p)
}
fn parse_device(
    id: String,
    state: u32,
    mut name: String,
    display: String,
    node: &str,
    form: u16,
) -> Option<Device> {
    if !id.starts_with("{0.0.0.00000000}.{") || state & (1 | 8) == 0 || state & (2 | 4) != 0 {
        return None;
    }
    let upper = node.to_ascii_uppercase();
    if upper.starts_with("BTHHFENUM")
        || upper.contains("BTHHFPAUDIO")
        || form == 5 && upper.contains("BTH") && !audio::stereo(node)
    {
        return None;
    }
    if name.is_empty() {
        name = display.clone()
    }
    if name.is_empty() {
        name = "Аудиовыход".into()
    }
    let bluetooth = audio::stereo(node);
    let mut apple = apple_pid(node);
    let lower = name.to_lowercase();
    let model = apple.and_then(AirPods::from_pid);
    // Mini 3 and Mini 3 Pro have their own silhouettes. Keep the actual
    // endpoint name for exact community matching instead of labeling it Mini 2.
    let mini_name = [
        "станция мини",
        "station mini",
        "станция міні",
        "станція міні",
    ]
    .iter()
    .any(|prefix| {
        lower
            .split_once(*prefix)
            .is_some_and(|(_, suffix)| !suffix.trim_start().starts_with('3'))
    });
    #[cfg(feature = "mini2")]
    let mini_name = mini_name || id.eq_ignore_ascii_case(audio::mini_id());
    let kind = if let Some((_, style)) = apple.and_then(beats) {
        if style == BeatsStyle::Headband {
            Kind::Phones
        } else {
            Kind::Buds
        }
    } else if model.is_some_and(AirPods::over_ear)
        || (model.is_none() && lower.contains("airpods max"))
    {
        Kind::Max
    } else if model.is_some() || lower.contains("airpods") {
        Kind::Buds
    } else if mini_name {
        Kind::Mini
    } else if lower.contains("станция макс") || lower.contains("station max") {
        Kind::Tower
    } else if matches!(form, 3 | 5)
        || lower.contains("headphone")
        || lower.contains("buds")
        || lower.contains("наушник")
        || lower.contains("vault white")
    {
        Kind::Phones
    } else {
        Kind::Speaker
    };
    if !kind.headphone() {
        apple = None
    }
    let aux = lower.contains("fifine")
        || lower.contains("voice changer")
        || lower.contains("virtual audio")
        || display.to_lowercase().contains("wi-fi")
        || matches!(form, 7 | 8);
    if !bluetooth && (lower.contains("realtek") || name == display) && !display.is_empty() {
        name = display;
    }
    if name.len() > 200 {
        name = name.chars().take(72).collect()
    }
    let battery = if state == 1 && (bluetooth || node.starts_with("USB\\")) {
        node_battery(node)
    } else {
        None
    };
    Some(Device {
        id,
        name,
        kind,
        active: state == 1,
        bluetooth,
        apple,
        auxiliary: aux,
        battery,
    })
}
pub fn list() -> Option<Vec<Device>> {
    let enumerator = Object::enumerator()?;
    let mut ptr = null_mut();
    let mut out = Vec::new();
    unsafe {
        let hr = invoke!(enumerator,3,u32=>0,u32=>9,*mut Raw=>&mut ptr);
        let list = Object::owned(hr, ptr)?;
        let mut count = 0u32;
        if invoke!(list,3,*mut u32=>&mut count) < 0 {
            return None;
        }
        for i in 0..count.min(256) {
            let mut p = null_mut();
            let hr = invoke!(list,4,u32=>i,*mut Raw=>&mut p);
            let Some(o) = Object::owned(hr, p) else {
                continue;
            };
            let mut state = 0;
            if invoke!(o,6,*mut u32=>&mut state) < 0 {
                continue;
            }
            let Some(id) = o.name(5) else { continue };
            let path = node_id(&id);
            let name = field(&id, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6");
            let display = field(&id, "{a45c254e-df1c-4efd-8020-67d146a850e0},14");
            let form = audio::property(
                &id,
                "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},0",
                RRF_RT_REG_DWORD,
            )
            .and_then(|v| v.first().copied())
            .unwrap_or(0);
            if let Some(dev) = parse_device(id, state, name, display, &path, form) {
                out.push(dev)
            }
        }
    }
    out.sort_unstable_by(|a, b| {
        let priority = |d: &Device| match d.kind {
            Kind::Max => 0,
            Kind::Buds => 1,
            Kind::Phones => 2,
            Kind::Mini => 3,
            Kind::Tower => 4,
            Kind::Speaker => 5,
        };
        (a.auxiliary, priority(a), &a.name, &a.id).cmp(&(b.auxiliary, priority(b), &b.name, &b.id))
    });
    Some(out)
}
fn node_battery(path: &str) -> Option<u8> {
    if path.is_empty() {
        return None;
    }
    let mut node = 0;
    let key = DEVPROPKEY {
        fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5),
        pid: 2,
    };
    unsafe {
        if CM_Locate_DevNodeW(&mut node, wide(path).as_ptr(), 0) != 0 {
            return None;
        }
        for _ in 0..4 {
            let mut size = 1;
            let mut val = 255;
            let mut ty = 0;
            if CM_Get_DevNode_PropertyW(node, &key, &mut ty, &mut val, &mut size, 0) == 0
                && ty == DEVPROP_TYPE_BYTE
                && size == 1
                && val <= 100
            {
                return Some(val);
            }
            let mut parent = 0;
            if CM_Get_Parent(&mut parent, node, 0) != 0 || parent == node {
                break;
            }
            let mut id = [0; 512];
            if CM_Get_Device_IDW(parent, id.as_mut_ptr(), 512, 0) != 0 {
                break;
            }
            let p = text(&id).to_ascii_uppercase();
            if !(p.starts_with("BTHENUM\\")
                || p.starts_with("BTHLE\\")
                || p.starts_with("USB\\VID_"))
            {
                break;
            }
            node = parent;
        }
    }
    None
}
pub fn select(id: &str) -> bool {
    id.starts_with("{0.0.0.00000000}.{") && System.active(id) && audio::choose(&System, id)
}
pub struct Volume {
    pub endpoint: Object,
    pub id: String,
}
impl Volume {
    pub fn open(id: &str) -> Option<Self> {
        if !id.starts_with("{0.0.0.00000000}.{") || !System.active(id) {
            return None;
        }
        let endpoint = Object::enumerator()?
            .get(id)?
            .activate(0x5CDF2C82_841E_4546_9722_0CF74078229A)?;
        Some(Self {
            endpoint,
            id: id.into(),
        })
    }
    pub fn read(&self) -> Option<(u8, bool)> {
        let mut v = 0f32;
        let mut muted = 0;
        unsafe {
            if invoke!(self.endpoint,9,*mut f32=>&mut v) < 0
                || invoke!(self.endpoint,15,*mut i32=>&mut muted) < 0
                || !(0.0..=1.).contains(&v)
            {
                return None;
            }
        }
        Some(((v * 100. + 0.5) as u8, muted != 0))
    }
    pub fn set(&self, value: u8) -> bool {
        if audio::current().as_ref() != Some(&self.id) || value > 100 {
            return false;
        }
        unsafe { invoke!(self.endpoint,7,f32=>value as f32/100.,*const GUID=>null()) >= 0 }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const TEST_ID: &str = "{0.0.0.00000000}.{00000000-0000-0000-0000-000000000001}";
    fn fixture(path: &str, state: u32) -> Option<Device> {
        parse_device(
            TEST_ID.into(),
            state,
            "AirPods Max".into(),
            String::new(),
            path,
            3,
        )
    }
    #[test]
    fn mini_three_can_use_a_model_file_without_becoming_a_mini_two() {
        for name in [
            "Яндекс Станция Мини 3",
            "Станция Мини 3 Про",
            "Station Mini 3 Pro",
            "Station Mini3",
            "Станція Міні 3",
        ] {
            let d = parse_device(TEST_ID.into(), 1, name.into(), String::new(), "test", 1).unwrap();
            assert_eq!(d.kind, Kind::Speaker, "{name}");
            assert_eq!(d.name, name);
            let body = format!("traypods 1\nname {name}\ncolor 121212 232323 343434 454545 Test\ncylinder 1 0 0 0 88 64 88\n");
            let set = [crate::model_file::Model::parse(&body).unwrap()];
            assert!(crate::catalog::find(&set, &d).is_some());
        }
    }

    #[test]
    fn paired_station_routes_are_identified_without_machine_ids() {
        for (name, kind) in [
            ("Яндекс Станция Мини new", Kind::Mini),
            ("Yandex Station Mini", Kind::Mini),
            ("Yandex Station Max", Kind::Tower),
            ("Яндекс Станция Макс", Kind::Tower),
            ("Bluetooth speaker", Kind::Speaker),
        ] {
            let d = parse_device(
                TEST_ID.into(),
                8,
                name.into(),
                String::new(),
                r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}",
                1,
            )
            .unwrap();
            assert_eq!(d.kind, kind);
            assert!(d.bluetooth && !d.active);
        }
    }
    #[test]
    fn usb_mic_monitor_keeps_its_role_and_does_not_match_headphones() {
        for name in [
            "fifine  Microphone",
            "2- FIFINE Microphone",
            "FIFINE USB Microphone",
        ] {
            let d = parse_device(TEST_ID.into(), 1, name.into(), String::new(), "usb", 1).unwrap();
            assert!(d.fifine() && d.auxiliary && d.kind == Kind::Speaker);
            assert_eq!(
                d.card_name(),
                if name == "fifine  Microphone" {
                    "FIFINE Microphone"
                } else {
                    name
                }
            );
            assert!(
                !parse_device(TEST_ID.into(), 1, name.into(), String::new(), "usb", 3)
                    .unwrap()
                    .fifine()
            );
        }
        for name in [
            "FIFINE Headset",
            "FIFINE",
            "Microphone",
            "USB Microphone",
            "FIFINE Microphone Virtual",
            "FIFINE Mixer",
        ] {
            let d = parse_device(TEST_ID.into(), 1, name.into(), String::new(), "usb", 1).unwrap();
            assert!(!d.fifine());
        }
    }
    #[cfg(feature = "device-catalog")]
    #[test]
    fn published_names_reach_the_catalogue_after_windows_classification() {
        let settings = crate::prefs::Settings::default();
        let mut queue = crate::library::products::Pending::default();
        for line in include_str!("library/devices.txt").lines() {
            for name in line.split('|').skip(3) {
                for (node, form) in [
                    ("usb", 1),
                    (r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}", 3),
                ] {
                    let d = parse_device(TEST_ID.into(), 1, name.into(), String::new(), node, form)
                        .unwrap();
                    queue.begin();
                    assert!(
                        queue.request(&settings, &d, true),
                        "reserved by another family: {name}"
                    );
                }
            }
        }
    }
    #[test]
    fn both_station_names_and_vault_match_their_own_shapes() {
        for (name, expected, short) in [
            ("Станция Мини new", Kind::Mini, "Станция Мини 2"),
            ("Яндекс Станция Макс", Kind::Tower, "Станция Макс"),
            ("Vault White", Kind::Phones, "Vault White"),
            ("AirPods Max", Kind::Max, "AirPods Max"),
        ] {
            let d = parse_device(TEST_ID.into(), 1, name.into(), String::new(), "usb", 3).unwrap();
            assert_eq!(d.kind, expected);
            assert_eq!(d.short_name(), short);
        }
    }
    #[test]
    fn public_apple_models_match_windows_and_little_endian_advertisements() {
        let path = r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}_VID&0001004C_PID&";
        // One default animation key per product in the local 2.0.100.0 inventory.
        let keys = [
            0x03u8, 0x05, 0x06, 0x09, 0x0a, 0x0b, 0x0c, 0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14,
            0x16, 0x19, 0x1b, 0x1d, 0x1f, 0x24, 0x27, 0x2d, 0x2f, 0x30, 0x36,
        ];
        let mut beats_count = 0;
        for lo in keys {
            let pid = u16::from_le_bytes([lo, 0x20]);
            let node = format!("{path}{pid:04X}\\fixture");
            let d = parse_device(
                TEST_ID.into(),
                8,
                "Переименовано".into(),
                String::new(),
                &node,
                3,
            )
            .unwrap();
            assert_eq!(d.apple, Some(pid));
            assert!(d.bluetooth && !d.active && d.kind.headphone());
            let mut pkt = [0xff; 27];
            pkt[..5].copy_from_slice(&[7, 25, 1, lo, 0x20]);
            let sample = crate::battery::from_public_prefix(&pkt, -40).unwrap();
            assert_eq!(sample.pid, pid);
            assert_eq!(
                crate::battery::match_device(core::slice::from_ref(&d), pid),
                Some(0)
            );
            if let Some((name, style)) = beats(pid) {
                beats_count += 1;
                assert_eq!(d.short_name(), name);
                assert_eq!(d.kind == Kind::Phones, style == BeatsStyle::Headband);
                assert_eq!(
                    (sample.level, sample.case, sample.open),
                    (None, None, false)
                );
            } else {
                assert_eq!(d.short_name(), AirPods::from_pid(pid).unwrap().name());
            }
            assert_eq!(apple_pid(&node.replace("004C", "004D")), None);
        }
        assert_eq!(beats_count, 12);
        for bad in ["200A1", "200", "203F", "ABCD", "200G"] {
            assert_eq!(apple_pid(&format!("{path}{bad}\\X")), None)
        }
    }
    #[test]
    fn real_stereo_only() {
        let stereo = r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}_VID&0001004C_PID&200A\X";
        let d = fixture(stereo, 8).unwrap();
        assert_eq!(d.apple, Some(0x200a));
        assert!(d.bluetooth && !d.active);
        assert_eq!(apple_pid(&stereo.replace("004C", "004D")), None);
        assert!(fixture("BTHHFENUM\\BTHHFPAUDIO\\X", 8).is_none());
        assert!(fixture(stereo, 2).is_none());
        assert!(fixture(stereo, 4).is_none());
        assert!(parse_device(
            "{0.0.1.00000000}.{capture}".into(),
            1,
            "".into(),
            "".into(),
            "x",
            2
        )
        .is_none());
    }
    #[test]
    fn usb_and_unknown() {
        let d = fixture("usb", 1).unwrap();
        assert!(!d.bluetooth);
        assert_eq!(d.apple, None);
        assert_eq!(d.battery, None)
    }
}
