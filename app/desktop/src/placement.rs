//! Device cards use logical coordinates. Their bitmap, visible crop and input
//! transform share a scale. No part of a sliding card crosses a monitor edge.
use windows_sys::Win32::Foundation::{POINT, RECT, SIZE};
// Includes the translucent shadow. The solid face is about 199 × 206 px
// at the compact setting and 100% display scaling.
pub const DEVICE_W: i32 = 330;
pub const DEVICE_H: i32 = 344;

pub fn smooth(x: f32) -> f32 {
    let a = x.clamp(0., 1.);
    a * a * (3. - 2. * a)
}
// (1+x) exp(-x), normalized at the end of the animation. The
// approximation uses repeated squaring so a no_std build needs no libm.
pub fn rise(t: f32) -> f32 {
    let x = t.clamp(0., 1.) * 8.1;
    let y = x / 64.;
    let mut a = 1. - y * (1. - y * (0.5 - y / 6.));
    for _ in 0..6 {
        a *= a;
    }
    (((1. + x) * a - 0.00277) / 0.99723).clamp(0., 1.)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardSize {
    #[default]
    Small,
    Medium,
    Large,
}
impl CardSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];
    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Маленький",
            Self::Medium => "Средний",
            Self::Large => "Большой",
        }
    }
    pub fn token(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }
    pub fn dpi(self, monitor_dpi: u32, area: RECT) -> u32 {
        let base = match self {
            Self::Small => 64,
            Self::Medium => 80,
            Self::Large => 96,
        };
        let desired = (monitor_dpi.clamp(96, 336) * base + 48) / 96;
        let fit = |n: i32, extent: u32| (n.max(0) as u32).saturating_mul(96) / extent;
        // A short work area or very high DPI must not hide the controls.
        desired
            .min(fit(area.right - area.left, DEVICE_W as u32))
            .min(fit(area.bottom - area.top, DEVICE_H as u32))
            .max(1)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Center,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}
impl Position {
    pub const ALL: [Self; 7] = [
        Self::Center,
        Self::Top,
        Self::Bottom,
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Center => "По центру",
            Self::Top => "Сверху по центру",
            Self::Bottom => "Снизу по центру",
            Self::TopLeft => "Слева вверху",
            Self::TopRight => "Справа вверху",
            Self::BottomLeft => "Слева внизу",
            Self::BottomRight => "Справа внизу",
        }
    }
    pub fn token(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::TopLeft => "top-left",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomRight => "bottom-right",
        }
    }
    fn axes(self) -> (i32, i32) {
        match self {
            Self::Center => (0, 0),
            Self::Top => (0, -1),
            Self::Bottom => (0, 1),
            Self::TopLeft => (-1, -1),
            Self::TopRight => (1, -1),
            Self::BottomLeft => (-1, 1),
            Self::BottomRight => (1, 1),
        }
    }
    pub fn intro(self) -> u64 {
        if self == Self::Center {
            300
        } else {
            400
        }
    }
    pub fn outro(self) -> u64 {
        if self == Self::Center {
            220
        } else {
            170
        }
    }
    pub fn frame(
        self,
        area: RECT,
        screen_dpi: u32,
        w: i32,
        h: i32,
        elapsed: u64,
        remaining: u64,
    ) -> Frame {
        let (ax, ay) = self.axes();
        let pad = (screen_dpi * 10 / 96) as i32;
        let entry = (elapsed as f32 / self.intro() as f32).min(1.);
        let exit = (remaining as f32 / self.outro() as f32).min(1.);
        let progress = entry.min(exit);
        let (shift, fade) = if self == Self::Center {
            (0., progress)
        } else {
            // A critically damped entrance, matching the reference motion.
            // Use the same travel in logical pixels for all seven positions.
            let shift = rise(entry).max(1. - smooth(exit));
            (shift, (progress * 16.).min(1.))
        };
        let opacity = (255. * fade * fade * (3. - 2. * fade) + 0.5) as u8;
        let axis = |dir: i32, slide: bool, lo: i32, hi: i32, len: i32| {
            let space = (hi - lo - len).max(0);
            let margin = pad.min(space / 2);
            let anchor = lo
                + match dir {
                    -1 => margin,
                    1 => space - margin,
                    _ => space / 2,
                };
            let offset = if slide {
                dir * (((margin + len - 1) as f32 * shift + 0.5) as i32)
            } else {
                0
            };
            let full = anchor + offset;
            let begin = full.max(lo);
            let end = (full + len).min(hi);
            (begin, begin - full, (end - begin).max(1))
        };
        let (x, sx, cx) = axis(ax, true, area.left, area.right, w);
        let (y, sy, cy) = axis(ay, ax == 0, area.top, area.bottom, h);
        Frame {
            pos: POINT { x, y },
            src: POINT { x: sx, y: sy },
            size: SIZE { cx, cy },
            opacity,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CardStyle {
    pub size: CardSize,
    pub position: Position,
    pub theme: crate::theme::Theme,
}
pub struct Frame {
    pub pos: POINT,
    pub src: POINT,
    pub size: SIZE,
    pub opacity: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_size_and_direction_are_consistent_on_each_monitor() {
        let screens = [
            (
                RECT {
                    left: 0,
                    top: 0,
                    right: 3440,
                    bottom: 1392,
                },
                96,
            ),
            (
                RECT {
                    left: -1920,
                    top: -243,
                    right: 0,
                    bottom: 804,
                },
                120,
            ),
            (
                RECT {
                    left: 128,
                    top: -1440,
                    right: 2600,
                    bottom: 0,
                },
                144,
            ),
            (
                RECT {
                    left: 1400,
                    top: 41,
                    right: 5240,
                    bottom: 2160,
                },
                192,
            ),
            (
                RECT {
                    left: -300,
                    top: 0,
                    right: -1,
                    bottom: 334,
                },
                288,
            ),
        ];
        for (area, screen_dpi) in screens {
            for size in CardSize::ALL {
                let dpi = size.dpi(screen_dpi, area) as i32;
                let (w, h) = ((DEVICE_W * dpi + 48) / 96, (DEVICE_H * dpi + 48) / 96);
                assert!(w <= area.right - area.left && h <= area.bottom - area.top);
                for p in Position::ALL {
                    let full = p.frame(area, screen_dpi, w, h, 900, 900);
                    assert_eq!((full.size.cx, full.size.cy, full.opacity), (w, h, 255));
                    let (xdir, ydir) = p.axes();
                    let anchored = |dir, lo: i32, hi: i32, len, pos| {
                        let gap = hi - lo - len;
                        let padding = (screen_dpi as i32 * 10 / 96).min(gap / 2);
                        assert_eq!(
                            pos,
                            match dir {
                                -1 => lo + padding,
                                1 => hi - padding - len,
                                _ => lo + gap / 2,
                            }
                        );
                    };
                    anchored(xdir, area.left, area.right, w, full.pos.x);
                    anchored(ydir, area.top, area.bottom, h, full.pos.y);
                    for entering in [true, false] {
                        let duration = if entering { p.intro() } else { p.outro() };
                        let mut last = (0, 0, 0);
                        for t in 0..=duration {
                            let (e, r) = if entering { (t, 2500) } else { (5000, t) };
                            let f = p.frame(area, screen_dpi, w, h, e, r);
                            let (cx, cy) = (f.size.cx, f.size.cy);
                            assert!(f.pos.x >= area.left && f.pos.y >= area.top);
                            assert!(f.pos.x + cx <= area.right && f.pos.y + cy <= area.bottom);
                            assert!(cx > 0 && cy > 0 && f.src.x >= 0 && f.src.y >= 0);
                            assert!(f.src.x + cx <= w && f.src.y + cy <= h);
                            assert!(cx >= last.0 && cy >= last.1 && f.opacity >= last.2);
                            last = (cx, cy, f.opacity);
                            if t == 0 {
                                assert_eq!(f.opacity, 0)
                            }
                            if xdir == 0 {
                                assert_eq!((f.pos.x, cx), (full.pos.x, w))
                            }
                            if xdir != 0 || ydir == 0 {
                                assert_eq!((f.pos.y, cy), (full.pos.y, h))
                            }
                            if xdir != 0 {
                                assert!((f.pos.x - f.src.x - full.pos.x) * xdir >= 0)
                            }
                            if xdir == 0 && ydir != 0 {
                                assert!((f.pos.y - f.src.y - full.pos.y) * ydir >= 0)
                            }
                        }
                        assert_eq!(last, (w, h, 255));
                    }
                }
            }
        }
    }
}
