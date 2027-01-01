include!(concat!(env!("OUT_DIR"), "/strings.rs"));

#[cfg(not(test))]
use core::sync::atomic::{AtomicU8, Ordering};
#[cfg(not(test))]
static ACTIVE: AtomicU8 = AtomicU8::new(0);
#[cfg(test)]
std::thread_local! {static TEST_ACTIVE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };}

pub(crate) fn active() -> u8 {
    #[cfg(test)]
    return TEST_ACTIVE.get();
    #[cfg(not(test))]
    ACTIVE.load(Ordering::Relaxed)
}
#[inline(never)]
pub(crate) fn text(key: Key) -> &'static str {
    let i = key as usize * PACKS.len() + active() as usize;
    &TEXT[OFFSETS[i] as usize..OFFSETS[i + 1] as usize]
}

// Preference 0 follows Windows. Explicit choices are 1-based. Only the ISO
// language code goes on disk, so adding a file cannot shift a saved choice.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Language(u8);
impl Language {
    pub const WINDOWS: Self = Self(0);
    #[cfg(test)]
    pub const RU: Self = Self(1);
    #[cfg(test)]
    pub const EN: Self = Self(2);
    pub fn parse(token: &str) -> Option<Self> {
        PACKS
            .iter()
            .position(|p| p.2.get(1..) == Some(token))
            .map(|i| Self(i as u8 + 1))
    }

    fn resolve(self, ui_language: u16) -> u8 {
        if self != Self::WINDOWS {
            return self.0 - 1;
        }
        // Primary language ID, independent of keyboard layout or the regional variant.
        PACKS
            .iter()
            .position(|p| p.0 == ui_language & 0x03ff)
            .unwrap_or(1) as u8
    }
    // Only used on launch, manual choice and Windows settings changes.
    pub fn apply(self) -> bool {
        #[cfg(not(test))]
        let id = if self == Self::WINDOWS {
            unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }
        } else {
            0
        };
        #[cfg(test)]
        let id = 0x0419;
        let next = self.resolve(id);
        #[cfg(test)]
        return TEST_ACTIVE.replace(next) != next;
        #[cfg(not(test))]
        {
            // Use native Cancel/Close controls, including their accelerators.
            // This affects only the calling UI thread. Missing Windows resources
            // fall back to the available system language.
            let primary = PACKS[next as usize].0;
            let locale = if id & 0x03ff == primary {
                id
            } else {
                0x0400 | primary
            };
            unsafe {
                windows_sys::Win32::Globalization::SetThreadUILanguage(locale);
            }
            ACTIVE.swap(next, Ordering::Relaxed) != next
        }
    }
}

// A single, strictly bounded switch. Only the resolved locale is passed,
// even when Windows language detection is enabled in the tray.
#[allow(dead_code)]
pub(crate) fn wizard_argument() -> alloc::string::String {
    format!("--{}", &PACKS[active() as usize].2[1..])
}
