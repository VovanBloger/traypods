//! Per-renderer preferences. Never intercept keyboard input; use
//! RegisterHotKey and listen for a new chord only in a focused editor.
use crate::{
    devices::Device,
    models::StationColor,
    os,
    placement::{CardSize, CardStyle, Position},
    theme::Theme,
};
use alloc::{string::String, vec::Vec};
use core::fmt::Write;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
pub(crate) const FILE: &str = "TrayPods.ini";
pub const SWITCH: &str = "cycle";
pub const OSD: &str = "volume";
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub struct Chord {
    pub mods: u32,
    pub vk: u32,
}
impl Chord {
    pub fn new(mods: u32, vk: u32) -> Option<Self> {
        let valid = (0x30..=0x39).contains(&vk)
            || (0x41..=0x5a).contains(&vk)
            || (0x70..=0x87).contains(&vk)
            || vk == 0x20;
        (valid
            && mods & !(MOD_ALT | MOD_CONTROL | MOD_SHIFT) == 0
            && (mods & (MOD_CONTROL | MOD_ALT) != 0 || (mods == MOD_SHIFT && vk >= 0x70)))
            .then_some(Self { mods, vk })
    }
    pub fn label(self) -> String {
        let mut s = String::new();
        for (k, n) in [
            (MOD_CONTROL, "Ctrl+"),
            (MOD_ALT, "Alt+"),
            (MOD_SHIFT, "Shift+"),
        ] {
            if self.mods & k != 0 {
                s.push_str(n)
            }
        }
        match self.vk {
            32 => s.push_str(tr!(Space)),
            112..=135 => s.push_str(&format!("F{}", self.vk - 111)),
            v => s.push(v as u8 as char),
        }
        s
    }
    pub fn from_keydown(vk: u32) -> Option<Self> {
        let mut mods = 0;
        for (bit, code) in [
            (MOD_CONTROL, VK_CONTROL),
            (MOD_ALT, VK_MENU),
            (MOD_SHIFT, VK_SHIFT),
        ] {
            if unsafe { GetKeyState(code as i32) } < 0 {
                mods |= bit
            }
        }
        Self::new(mods, vk)
    }
}
#[derive(PartialEq, Eq, Debug, Clone)]
pub struct Rule {
    pub id: String,
    pub auto: bool,
    pub in_cycle: bool,
    pub hot: Option<Chord>,
    pub color: Option<StationColor>,
    pub finish: u8,
}
impl Rule {
    fn command(id: &str, hot: Option<Chord>) -> Self {
        Self {
            id: id.into(),
            auto: false,
            in_cycle: false,
            hot,
            color: None,
            finish: 0,
        }
    }
}
#[derive(PartialEq, Eq, Debug, Clone)]
pub struct Settings {
    pub language: crate::i18n::Language,
    pub rules: Vec<Rule>,
    pub catalog: &'static [crate::model_file::Model],
    #[cfg(feature = "device-catalog")]
    pub(crate) downloaded: Vec<&'static crate::model_file::Model>,
    pub hud: bool,
    pub island: bool,
    pub auto_updates: bool,
    pub primary: bool,
    pub style: CardStyle,
    pub automatic: bool,
    // Preserve both reserved fields when loading and saving v1 files.
    pub(crate) reserved: [bool; 2],
    #[cfg(feature = "mini2")]
    pub mini_start: bool,
    #[cfg(feature = "mini2")]
    pub mini_buffer: bool,
    pub threshold: i16,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Default::default(),
            catalog: &[],
            #[cfg(feature = "device-catalog")]
            downloaded: Vec::new(),
            rules: vec![
                Rule::command(SWITCH, Chord::new(MOD_CONTROL | MOD_ALT, 32)),
                Rule::command(OSD, None),
            ],
            hud: true,
            island: false,
            auto_updates: true,
            primary: true,
            style: CardStyle::default(),
            automatic: true,
            reserved: [false, false],
            #[cfg(feature = "mini2")]
            mini_start: true,
            #[cfg(feature = "mini2")]
            mini_buffer: true,
            threshold: -55,
        }
    }
}
pub(crate) fn valid(id: &str) -> bool {
    if id == SWITCH || id == OSD {
        return true;
    }
    let Some(x) = id
        .strip_prefix("{0.0.0.00000000}.{")
        .and_then(|s| s.strip_suffix('}'))
    else {
        return false;
    };
    x.len() == 36
        && x.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
impl Settings {
    pub fn load() -> Self {
        let settings = os::app_path(FILE)
            .and_then(|p| os::read_prefix(&p, 65537))
            .filter(|b| b.len() <= 65536)
            .map(|b| Self::parse(&String::from_utf8_lossy(&b)))
            .unwrap_or_default();
        #[cfg(feature = "mini2")]
        let settings = {
            let mut settings = settings;
            crate::profile::apply(&mut settings);
            settings
        };
        settings
    }
    fn parse(doc: &str) -> Self {
        let mut result = Self::default();
        for line in doc.lines().take(513) {
            let mut f = line.split_whitespace();
            match f.next() {
                Some("v1") => {
                    result.hud = f.next() != Some("0");
                    result.automatic = f.next() != Some("0");
                    result.threshold = f
                        .next()
                        .and_then(|x| x.parse::<i16>().ok())
                        .unwrap_or(-55)
                        .clamp(-75, -35);
                    result.primary = f.next() != Some("0");
                    let size = f.next();
                    let position = f.next();
                    let theme = f.next();
                    let slots = [f.next(), f.next()];
                    {
                        result.reserved = slots.map(|v| v == Some("1"));
                    }
                    // Older readers ignore the trailing OSD choice.
                    // Keep the old positional fields and the full capacity of 512 bindings.
                    result.language = f
                        .clone()
                        .find_map(crate::i18n::Language::parse)
                        .unwrap_or_default();
                    let display = f.next();
                    result.island = display == Some("island");
                    result.auto_updates =
                        display != Some("manual-updates") && f.next() != Some("manual-updates");
                    result.style = CardStyle {
                        theme: Theme::ALL
                            .into_iter()
                            .find(|t| Some(t.token()) == theme)
                            .unwrap_or_default(),
                        size: CardSize::ALL
                            .into_iter()
                            .find(|s| Some(s.token()) == size)
                            .unwrap_or_default(),
                        position: Position::ALL
                            .into_iter()
                            .find(|p| Some(p.token()) == position)
                            .unwrap_or_default(),
                    };
                }
                Some("bind") => {
                    let Some(id) = f.next().filter(|id| valid(id)) else {
                        continue;
                    };
                    let auto = f.next() == Some("1");
                    let in_cycle = f.next() == Some("1");
                    let (Some(mods), Some(vk)) = (
                        f.next().and_then(|x| x.parse().ok()),
                        f.next().and_then(|x| x.parse().ok()),
                    ) else {
                        continue;
                    };
                    let hot = Chord::new(mods, vk).filter(|&c| !result.conflict(id, c));
                    // Optional final field. Old files have no finish and older
                    // readers can still use every shortcut in the same file.
                    let token = f.next().filter(|_| id != SWITCH && id != OSD);
                    let color = token.and_then(|token| {
                        StationColor::ALL.into_iter().find(|c| c.token() == token)
                    });
                    let finish = token
                        .and_then(|s| s.strip_prefix("paint"))
                        .and_then(|s| s.parse::<u8>().ok())
                        .filter(|v| (*v as usize) < crate::model_file::FINISHES)
                        .unwrap_or(0);
                    let rule = Rule {
                        id: id.into(),
                        auto,
                        in_cycle,
                        hot,
                        color,
                        finish,
                    };
                    if let Some(r) = result.edit(id) {
                        *r = rule
                    } else if result.rules.len() < 512 {
                        result.rules.push(rule)
                    }
                }
                _ => {}
            }
        }
        result
    }
    #[cfg(all(test, feature = "device-catalog"))]
    pub(crate) fn reloaded(&self) -> Self {
        Self::parse(&self.encode())
    }
    pub(crate) fn encode(&self) -> String {
        let slots = self.reserved;
        let mut out = format!(
            "v1 {} {} {} {} {} {} {} {} {}{}{}{}\n",
            self.hud as u8,
            self.automatic as u8,
            self.threshold,
            self.primary as u8,
            self.style.size.token(),
            self.style.position.token(),
            self.style.theme.token(),
            slots[0] as u8,
            slots[1] as u8,
            if self.island { " island" } else { "" },
            if self.auto_updates {
                ""
            } else {
                " manual-updates"
            },
            self.language.flag()
        );
        for r in &self.rules {
            let k = r.hot.unwrap_or(Chord { mods: 0, vk: 0 });
            let _ = write!(
                out,
                "bind {} {} {} {} {}",
                r.id, r.auto as u8, r.in_cycle as u8, k.mods, k.vk
            );
            if let Some(c) = r.color {
                out.push(' ');
                out.push_str(c.token());
            } else if r.finish != 0 {
                let _ = write!(out, " paint{}", r.finish);
            }
            out.push('\n');
        }
        out
    }
    pub fn save(&self) -> bool {
        os::atomic_report(FILE, &self.encode())
    }
    pub fn rule(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.id == id)
    }
    pub fn edit(&mut self, id: &str) -> Option<&mut Rule> {
        self.rules.iter_mut().find(|r| r.id == id)
    }
    pub fn station_color(&self, d: &Device) -> Option<StationColor> {
        if d.auxiliary {
            return None;
        }
        let default = d.kind.station_default()?;
        Some(self.rule(&d.id).and_then(|r| r.color).unwrap_or(default))
    }
    pub fn conflict(&self, id: &str, c: Chord) -> bool {
        self.rules.iter().any(|r| r.id != id && r.hot == Some(c))
    }
    pub fn discover(&mut self, d: &[Device]) {
        for dev in d {
            if self.rule(&dev.id).is_none() && self.rules.len() < 512 {
                self.rules.push(Rule {
                    id: dev.id.clone(),
                    auto: dev.kind.headphone() && !dev.auxiliary,
                    in_cycle: !dev.auxiliary,
                    hot: None,
                    color: None,
                    finish: 0,
                })
            }
        }
    }
    pub fn wants(&self, d: &Device) -> bool {
        self.automatic && self.rule(&d.id).is_some_and(|r| r.auto)
    }
    pub fn next<'a>(&self, devices: &'a [Device], current: &str) -> Option<&'a Device> {
        let available = |d: &&Device| {
            d.id != current && d.active && self.rule(&d.id).is_some_and(|r| r.in_cycle)
        };
        let start = devices
            .iter()
            .position(|d| d.id == current)
            .map_or(0, |i| i + 1);
        devices[start..]
            .iter()
            .chain(devices[..start].iter())
            .find(available)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::Kind;
    const USB: &str = "{0.0.0.00000000}.{aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa}";
    #[test]
    fn language_flag_keeps_legacy_format_and_all_512_rules() {
        use crate::i18n::Language;
        let mut old = Settings::default();
        for id in 0..510u32 {
            old.rules.push(Rule::command(
                &format!("{{0.0.0.00000000}}.{{aaaaaaaa-bbbb-cccc-dddd-{id:012}}}"),
                None,
            ));
        }
        assert_eq!(old.rules.len(), 512);
        for island in [true, false] {
            for updates in [true, false] {
                old.island = island;
                old.auto_updates = updates;
                let before = old.encode();
                assert!(!before.contains("lang="));
                assert_eq!(Settings::parse(&before), old);
                for lang in Language::ALL {
                    let mut current = old.clone();
                    current.language = lang;
                    let encoded = current.encode();
                    assert_eq!(Settings::parse(&encoded), current);
                    assert_eq!(encoded.lines().count(), 513);
                    if !lang.flag().is_empty() {
                        assert_eq!(encoded.replace(lang.flag(), ""), before);
                        assert_eq!(
                            Settings::parse(&encoded.replace(lang.flag(), " lang=xyz")),
                            old
                        );
                    }
                }
            }
        }
    }
    fn new(id: &str, aux: bool, active: bool) -> Device {
        Device {
            id: id.into(),
            kind: Kind::Phones,
            name: "Test".into(),
            active,
            bluetooth: false,
            apple: None,
            battery: None,
            auxiliary: aux,
        }
    }
    #[test]
    fn update_opt_out_keeps_display_keys_and_device_rules() {
        let mut s = Settings::default();
        s.discover(&[new(USB, false, true)]);
        for island in [true, false] {
            s.island = island;
            let previous = s.encode();
            assert!(Settings::parse(&previous).auto_updates);
            s.auto_updates = false;
            assert_eq!(Settings::parse(&s.encode()), s);
            s.auto_updates = true;
            assert_eq!(s.encode(), previous);
        }
    }
    #[test]
    fn volume_position_round_trip_preserves_old_preferences() {
        let header = "v1 1 0 -55 1 medium bottom system 1 1";
        let old = Settings::parse(header);
        assert!(!old.island && old.hud);
        assert_eq!(old, Settings::parse(&format!("{header} unsupported")));
        assert!(old.encode().starts_with(&format!("{header}\n")));
        let mut next = old.clone();
        next.island = true;
        let mut read = Settings::parse(&next.encode());
        assert_eq!(read, next);
        read.island = false;
        assert_eq!(read, old);
    }
    #[test]
    fn display_pref_compatible_with_earlier_files() {
        let mut s = Settings::parse("v1 1 0 -55");
        assert_eq!(s.style, CardStyle::default());
        assert!(s.primary);
        assert!(!s.automatic);
        s.primary = false;
        assert_eq!(s, Settings::parse(&s.encode()));
        assert!(Settings::parse("v1 1 1 -130").threshold >= -75);
        let invalid = Settings::parse("v1 1 0 -55 0 huge bottom-right");
        assert_eq!(invalid.style.size, CardSize::Small);
        assert_eq!(invalid.style.position, Position::BottomRight);
        assert_eq!(
            Settings::parse("v1 1 0 -55 1 medium somewhere")
                .style
                .position,
            Position::Center
        );
        for size in CardSize::ALL {
            for position in Position::ALL {
                for theme in Theme::ALL {
                    s.style = CardStyle {
                        size,
                        position,
                        theme,
                    };
                    assert_eq!(s, Settings::parse(&s.encode()))
                }
            }
        }
        for header in [
            "v1 1 0 -55 0 medium top-left",
            "v1 1 0 -55 0 medium top-left blue",
        ] {
            let s = Settings::parse(header);
            assert!(!s.primary && !s.automatic);
            assert_eq!(
                s.style,
                CardStyle {
                    size: CardSize::Medium,
                    position: Position::TopLeft,
                    theme: Theme::Windows
                }
            );
        }
    }
    #[test]
    fn station_finish_is_bound_to_one_render_endpoint() {
        use StationColor::*;
        let mut mini = new(USB, false, true);
        mini.kind = Kind::Mini;
        let mut a = new(
            "{0.0.0.00000000}.{bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb}",
            false,
            false,
        );
        a.kind = Kind::Tower;
        let mut b = new(
            "{0.0.0.00000000}.{cccccccc-cccc-cccc-cccc-cccccccccccc}",
            false,
            true,
        );
        b.kind = Kind::Tower;
        let mut p = Settings::parse(&format!("v1 0 0 -48 0\nbind {USB} 1 0 3 49\n"));
        p.discover(&[mini.clone(), a.clone(), b.clone()]);
        assert_eq!(p.station_color(&mini), Some(White));
        assert_eq!(p.station_color(&a), Some(Navy));
        for color in StationColor::ALL {
            p.edit(&a.id).unwrap().color = Some(color);
            p.edit(&mini.id).unwrap().color = Some(Burgundy);
            let mut saved = Settings::parse(&p.encode());
            saved.discover(&[b.clone(), mini.clone(), a.clone()]);
            assert_eq!(p, saved);
            assert_eq!(saved.station_color(&a), Some(color));
            assert_eq!(saved.station_color(&b), Some(Navy));
            assert_eq!(saved.station_color(&mini), Some(Burgundy));
            assert_eq!(saved.rule(USB).unwrap().hot, Chord::new(3, 49));
            assert!(!saved.automatic && !saved.hud && !saved.primary);
        }
        a.auxiliary = true;
        assert_eq!(p.station_color(&a), None);
        assert_eq!(p.station_color(&new(USB, false, true)), None);
        let malformed = Settings::parse(&format!(
            "bind {USB} 1 1 0 0 purple\nbind cycle 0 0 3 32 navy"
        ));
        assert_eq!(malformed.station_color(&mini), Some(White));
        assert_eq!(malformed.rule(SWITCH).unwrap().color, None);
    }
    #[test]
    fn saved_by_stable_id() {
        let mut p = Settings::default();
        p.discover(&[new(USB, false, true)]);
        p.edit(USB).unwrap().hot = Chord::new(3, 0x31);
        assert_eq!(Settings::parse(&p.encode()), p);
        assert!(!p.conflict(USB, Chord::new(3, 0x31).unwrap()));
        assert!(p.conflict(SWITCH, Chord::new(3, 0x31).unwrap()));
        assert_eq!(Chord::new(3, 0x31).unwrap().label(), "Ctrl+Alt+1");
        assert!(Chord::new(0, 65).is_none());
        assert!(Chord::new(MOD_SHIFT, 65).is_none());
        assert_eq!(Settings::parse("bind camera 1 1 2 65\nbind {0.0.1.00000000}.{aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa} 1 1 2 65").rules.len(),2);
    }
    #[test]
    fn skips_aux_and_unplugged() {
        let list = [
            new("a", false, true),
            new("b", true, true),
            new("c", false, false),
            new("d", false, true),
        ];
        let mut p = Settings::default();
        p.discover(&list);
        assert_eq!(p.next(&list, "a").unwrap().id, "d");
        assert_eq!(p.next(&list, "d").unwrap().id, "a");
        p.edit("a").unwrap().in_cycle = false;
        assert!(p.next(&list, "d").is_none());
        assert!(!p.wants(&list[1]));
    }
}
