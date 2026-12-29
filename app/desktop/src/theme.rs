//! Remember the user's choice, not the transient colour of Windows.
//! The registry is read only on a fresh popup or a theme notification.
use windows_sys::{
    core::w,
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
    #[default]
    Windows,
}
impl Theme {
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::Windows];
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Светлая",
            Self::Dark => "Тёмная",
            Self::Windows => "Как в Windows",
        }
    }
    pub fn token(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Windows => "system",
        }
    }
    pub fn resolve(self, read_light: impl FnOnce() -> bool) -> &'static Palette {
        match self {
            Self::Light => &LIGHT,
            Self::Dark => &DARK,
            Self::Windows => {
                if read_light() {
                    &LIGHT
                } else {
                    &DARK
                }
            }
        }
    }
}

pub fn windows_light() -> bool {
    let mut value = 1u32;
    let mut bytes = core::mem::size_of_val(&value) as u32;
    // The app setting and the Shell (taskbar) setting can differ.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            core::ptr::null_mut(),
            (&mut value as *mut u32).cast(),
            &mut bytes,
        )
    };
    status != ERROR_SUCCESS || bytes != 4 || value != 0
}

// Packed RRGGBB colours before the renderer premultiplies alpha.
#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub top: u32,
    pub bottom: u32,
    pub glow: u32,
    pub ink: u32,
    pub secondary: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub close_face: u32,
    pub close_mark: u32,
    pub cell_border: u32,
    pub cell_empty: u32,
    pub track: u32,
    pub muted: u32,
    pub thumb_shadow: u32,
    pub object_shadow: u32,
    pub frame_shadow: u32,
    pub shadow_strength: f32,
    pub warning: u32,
}
pub static LIGHT: Palette = Palette {
    top: 0xffffff,
    bottom: 0xf9f9fb,
    glow: 0xfdfdfe,
    ink: 0x191a1e,
    secondary: 0x62636a,
    accent: 0x006cdb,
    on_accent: 0xffffff,
    close_face: 0xededf0,
    close_mark: 0x74767e,
    cell_border: 0xa5a6ab,
    cell_empty: 0xfbfbfd,
    track: 0xdcdce2,
    muted: 0x868893,
    thumb_shadow: 0xd2d3da,
    object_shadow: 0x596176,
    frame_shadow: 0x0e1120,
    shadow_strength: 1.,
    warning: 0xd53227,
};
pub static DARK: Palette = Palette {
    top: 0x212122,
    bottom: 0x1f1f20,
    glow: 0x343539,
    ink: 0xf7f7f8,
    secondary: 0xc5c6cc,
    accent: 0x90c5f4,
    on_accent: 0x10202f,
    close_face: 0x323234,
    close_mark: 0xc0c0c6,
    cell_border: 0xa1a1a7,
    cell_empty: 0x242426,
    track: 0x535359,
    muted: 0x929298,
    thumb_shadow: 0x111113,
    object_shadow: 0x020204,
    frame_shadow: 0x000000,
    shadow_strength: 1.72,
    warning: 0xff8177,
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_system_option_reads_the_windows_preference() {
        for (choice, want) in [(Theme::Dark, &DARK), (Theme::Light, &LIGHT)] {
            assert!(core::ptr::eq(
                choice.resolve(|| panic!("unexpected registry read")),
                want
            ));
        }
        for (light, want) in [(false, &DARK), (true, &LIGHT)] {
            assert!(core::ptr::eq(Theme::Windows.resolve(|| light), want));
        }
    }
    #[test]
    fn labels_have_contrast_on_both_palettes() {
        let luminance = |rgb: u32| {
            let channel = |shift: u32| {
                let v = ((rgb >> shift) & 255) as f32 / 255.;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0) + 0.05
        };
        let contrast = |a, b| {
            let (x, y) = (luminance(a), luminance(b));
            x.max(y) / x.min(y)
        };
        for p in [&LIGHT, &DARK] {
            for background in [p.top, p.bottom, p.glow] {
                for ink in [p.ink, p.secondary, p.accent] {
                    assert!(
                        contrast(background, ink) >= 4.5,
                        "{ink:x} on {background:x}"
                    );
                }
            }
            assert!(contrast(p.accent, p.on_accent) >= 4.5);
            assert!(contrast(p.close_face, p.close_mark) >= 3.);
        }
    }
}
