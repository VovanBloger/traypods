//! Small embedded language catalog. Device identity, commands and shortcuts
//! use their own stable identifiers and never depend on a translated title.
include!("../../locales/runtime.rs");

impl Language {
    pub const ALL: [Self; PACKS.len() + 1] = {
        let mut list = [Self::WINDOWS; PACKS.len() + 1];
        let mut index = 1;
        while index < list.len() {
            list[index] = Self(index as u8);
            index += 1;
        }
        list
    };
    pub fn label(self) -> &'static str {
        if self == Self::WINDOWS {
            tr!(System)
        } else {
            PACKS[self.0 as usize - 1].1
        }
    }
    pub fn flag(self) -> &'static str {
        if self == Self::WINDOWS {
            ""
        } else {
            PACKS[self.0 as usize - 1].2
        }
    }
}

#[cfg(test)]
#[path = "../../locales/compile.rs"]
#[allow(dead_code)]
mod compiler;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_is_based_on_display_language_not_keyboard() {
        for id in [0x0419, 0x0819, 0x0019] {
            assert_eq!(Language::WINDOWS.resolve(id), 0);
        }
        for id in [0x0409, 0x0809, 0] {
            assert_eq!(Language::WINDOWS.resolve(id), 1);
        }
        assert_eq!(Language::EN.resolve(0x0419), 1);
        assert_eq!(Language::RU.resolve(0x0409), 0);
        for (i, p) in PACKS.iter().enumerate() {
            let opt = Language::ALL[i + 1];
            assert_eq!(Language::WINDOWS.resolve(p.0 | 0x0400), i as u8);
            assert_eq!(Language::parse(opt.flag().trim()), Some(opt));
            assert_eq!(opt.label(), p.1);
            opt.apply();
            assert_eq!(wizard_argument(), format!("--{}", opt.flag().trim()));
        }
        Language::WINDOWS.apply();
    }
    #[test]
    fn every_translation_renders_the_correct_plain_and_formatted_text() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../locales");
        for lang in &Language::ALL[1..] {
            let code = lang.flag().strip_prefix(" lang=").unwrap();
            let raw = std::fs::read_to_string(folder.join(format!("{code}.txt"))).unwrap();
            let value = |key: &str| {
                raw.lines()
                    .filter_map(|l| l.split_once('='))
                    .find(|(k, _)| *k == key)
                    .unwrap()
                    .1
            };
            lang.apply();
            assert_eq!(tr!(Settings), value("Settings"));
            assert_eq!(
                tr!(NewVersion, "1.2.3"),
                value("NewVersion").replace("{0}", "1.2.3")
            );
            assert_eq!(
                tr!(ChargePair, "40%", 75),
                value("ChargePair")
                    .replace("{0}", "40%")
                    .replace("{1}", "75")
            );
        }
        Language::WINDOWS.apply();
    }
    #[test]
    fn every_entry_is_a_nonempty_utf8_slice() {
        assert_eq!((OFFSETS.len() - 1) % PACKS.len(), 0);
        assert_eq!(OFFSETS[0], 0);
        for pair in OFFSETS.windows(2) {
            assert!(!TEXT[pair[0] as usize..pair[1] as usize].trim().is_empty());
        }
        assert_eq!(*OFFSETS.last().unwrap() as usize, TEXT.len());
    }
}
