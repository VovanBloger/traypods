//! Connection cards. Static text, charge and the face are cached together
//! only for the lifetime of this popup. Real values never come from the demos.
use super::{Canvas, Card, Charge, Kind};
use crate::noise::Mode;
use crate::{
    art::{mix, pill, premul, sqrt},
    mesh,
    theme::Palette,
};
use windows_sys::Win32::Graphics::Gdi::{GdiFlush, DT_CENTER};

fn dist(x: f32, y: f32) -> f32 {
    sqrt(x * x + y * y)
}
fn cover(d: f32, aa: f32) -> f32 {
    (0.5 - d / aa).clamp(0., 1.)
}

// Approximation of the L^2.634 corner used in the design. Evaluate one
// octant, so the curve needs neither a power function nor a lookup texture.
fn face(x: f32, y: f32) -> f32 {
    let a = (x - 165.).abs() - 106.;
    let b = (y - 170.5).abs() - 111.5;
    let m = a.max(b);
    if a.min(b) <= 0. {
        return m - 43.;
    }
    let u = a.min(b) / m;
    m * (1. + u * u * (0.039815 + u * (0.553993 + u * (-0.377497 + u * (0.090037 - u * 0.005383)))))
        - 43.
}
fn stroke(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (u, v) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * u + (y - a.1) * v) / (u * u + v * v)).clamp(0., 1.);
    dist(x - a.0 - u * t, y - a.1 - v * t)
}

// Clockwise arc from twelve o'clock. The half-plane test avoids an atan
// per pixel, and a distance to each endpoint gives a round cap at any DPI.
pub(super) struct Arc {
    pub r: f32,
    pub half: f32,
    tip: (f32, f32),
    pct: u8,
}
impl Arc {
    pub fn new(r: f32, half: f32, pct: u8) -> Self {
        let pct = pct.min(100);
        let a = core::f32::consts::TAU * (pct as f32 * 0.01);
        Self {
            r,
            half,
            tip: (r * mesh::sin(a), -r * mesh::cos(a)),
            pct,
        }
    }
    pub fn paint(&self, c: &mut u32, x: f32, y: f32, aa: f32, track: u32, ink: u32) {
        let d = (dist(x, y) - self.r).abs();
        if d > self.half + aa {
            return;
        }
        let edge = cover(d - self.half, aa);
        let across = x * self.tip.1 - y * self.tip.0 >= 0.;
        let inside = if self.pct <= 50 {
            x >= 0. && across
        } else {
            x >= 0. || across
        };
        let value = if self.pct == 0 {
            0.
        } else if self.pct == 100 || inside {
            edge
        } else {
            let cap = dist(x - self.tip.0, y - self.tip.1).min(dist(x, y + self.r));
            cover(cap - self.half, aa)
        };
        *c = mix(*c, mix(track, ink, value / edge.max(0.00001)), edge);
    }
}

#[derive(Default)]
pub(crate) struct Backdrop {
    pub(super) mesh: crate::mesh::Playback,
    pub(crate) mode: Option<Mode>,
    pub(crate) slider: bool,
    pub(crate) open: Option<f32>,
    key: Option<(Card, Option<Mode>, bool, bool)>,
    data: Option<Canvas>,
}
impl Backdrop {
    fn reuse(&mut self, c: &mut Canvas, view: &Card, dark: bool) -> bool {
        let Some((old, mode, controls, night)) = &self.key else {
            return false;
        };
        let Some(data) = self.data.as_mut() else {
            return false;
        };
        if data.dpi != c.dpi
            || view != old
            || *mode != self.mode
            || *controls != self.slider
            || *night != dark
        {
            return false;
        }
        c.pixels().copy_from_slice(data.pixels());
        true
    }
    fn save(&mut self, c: &mut Canvas, view: &Card, dark: bool) {
        self.key = None;
        if !self.data.as_ref().is_some_and(|b| b.dpi == c.dpi) {
            self.data = None;
            let (w, h) = view.size();
            self.data = Canvas::new(w, h, c.dpi)
        }
        if let Some(b) = self.data.as_mut() {
            b.pixels().copy_from_slice(c.pixels());
            self.key = Some((view.clone(), self.mode, self.slider, dark))
        }
    }
}
fn badge(c: &mut Canvas, cx: i32, cy: i32, charge: Option<u8>, dark: bool) {
    let aa = 96. / c.dpi as f32;
    let w = c.width as usize;
    let h = c.height as usize;
    let bound = |n: i32| (n as f32 / aa).max(0.) as usize;
    let arc = Arc::new(11.55, 1.16, charge.unwrap_or(100));
    let ink = if charge.is_some_and(|v| v <= 10) {
        0xf44539
    } else if dark {
        0x34ce59
    } else {
        0x27c653
    };
    let track = if dark { 0x39393c } else { 0xe5e5e8 };
    let data = c.pixels();
    for iy in bound(cy - 16)..bound(cy + 17).min(h) {
        let y = (iy as f32 + 0.5) * aa - cy as f32;
        for ix in bound(cx - 16)..bound(cx + 17).min(w) {
            let x = (ix as f32 + 0.5) * aa - cx as f32;
            let p = &mut data[iy * w + ix];
            let mut rgb = *p;
            arc.paint(&mut rgb, x, y, aa, track, ink);
            if charge.is_none() {
                let d = stroke(x, y, (-5.1, 0.1), (-1.5, 4.)).min(stroke(
                    x,
                    y,
                    (-1.5, 4.),
                    (5.25, -4.1),
                ));
                rgb = mix(rgb, ink, cover(d - 1.15, aa));
            }
            *p = rgb | 0xff000000;
        }
    }
}

fn paint_face(
    c: &mut Canvas,
    view: &Card,
    kind: Kind,
    colors: &Palette,
    backdrop: &Backdrop,
    dark: bool,
) {
    let bg = if dark { 0x1c1c1e } else { 0xfbfbfb };
    let fg = if dark { 0xfafafc } else { 0x08080a };
    let aa = 96. / c.dpi as f32;
    let width = c.width as usize;
    let controls = backdrop.slider && view.level.is_some() && !view.connect;
    let mode = backdrop.mode.filter(|_| {
        kind == Kind::Max
            && view.ok
            && !view.connect
            && !matches!(view.power, Some(Charge::Estimate(_, Some(_))))
    });
    for (iy, row) in c.pixels().chunks_mut(width).enumerate() {
        let y = (iy as f32 + 0.5) * aa;
        for (ix, p) in row.iter_mut().enumerate() {
            let x = (ix as f32 + 0.5) * aa;
            let d = face(x, y);
            if d >= -aa {
                let edge = cover(d, aa);
                let u = (1. - face(x, y - 3.).max(0.) / 15.).max(0.);
                let v = (1. - d.max(0.) / 4.).max(0.);
                let shade = if dark { 0.31 } else { 0.21 };
                let opacity = edge + (1. - edge) * (shade * u * u + 0.08 * v * v);
                *p = premul(mix(0x0b0c10, bg, edge / opacity.max(0.00001)), opacity);
                continue;
            }
            let mut rgb = bg;
            if x > 268. && y < 62. {
                let a = (x - 283.).abs();
                let b = (y - 46.).abs();
                rgb = mix(
                    rgb,
                    if dark { 0x2c2c2f } else { 0xededf0 },
                    cover(dist(a, b) - 10.8, aa),
                );
                let t = ((a + b) * 0.5).min(3.56);
                rgb = mix(rgb, fg, cover(dist(a - t, b - t) - 0.77, aa));
            }
            if view.connect && y > 270. {
                pill(
                    &mut rgb,
                    x - 52.,
                    y - 274.,
                    226.,
                    38.,
                    19.,
                    colors.accent,
                    aa,
                );
            } else if controls && (277.0..310.0).contains(&y) {
                if let Some((level, muted)) = view.level {
                    let dy = y - 293.;
                    let stop = level.min(100) as f32 * 2.04;
                    let ink = if muted { colors.muted } else { colors.accent };
                    pill(
                        &mut rgb,
                        x - 55.,
                        dy + 2.8,
                        204.,
                        5.6,
                        2.8,
                        colors.track,
                        aa,
                    );
                    if stop > 0. {
                        pill(
                            &mut rgb,
                            x - 55.,
                            dy + 2.8,
                            stop.max(5.6),
                            5.6,
                            2.8,
                            ink,
                            aa,
                        )
                    }
                    let dx = x - 55. - stop;
                    rgb = mix(
                        rgb,
                        colors.thumb_shadow,
                        cover(dist(dx, dy - 0.6) - 8.1, aa),
                    );
                    rgb = mix(rgb, 0xffffff, cover(dist(dx, dy) - 7.3, aa));
                }
            }
            *p = 0xff000000 | rgb;
        }
    }
    // Keep the full user-assigned name on a second line if available.
    // DrawTextW ellipsizes inside each measured box, including at high DPI.
    if let Some((short, owner)) = view
        .title
        .split_once(" (")
        .filter(|(s, v)| !s.is_empty() && v.ends_with(')'))
    {
        c.heading(short, 65, 31, 200, 25, 20, fg);
        c.heading(&format!("({owner}"), 46, 55, 238, 25, 19, fg);
    } else {
        c.heading(&view.title, 65, 45, 200, 33, 20, fg);
    }
    // Keep captions legible at the 199 px setting.
    let font = if c.dpi <= 68 {
        17
    } else if c.dpi < 96 {
        15
    } else {
        14
    };
    let small = font - 2;
    let power = view.power.map(|p| match p {
        Charge::Estimate(n, _) | Charge::System(n) => n,
    });
    let (one, case) = match view.power {
        Some(Charge::System(n)) => (Some(format!("{n}%")), None),
        Some(Charge::Estimate(n, cs)) => (Some(format!("≈{n}%")), cs),
        None => (None, None),
    };
    let caption = |canvas: &Canvas, s: &str, y: i32, size: i32, color: u32| {
        canvas.text(s, 31, y - 11, 268, 22, size, false, color, DT_CENTER)
    };
    if !view.ok && !view.connect {
        // A pending or available endpoint must never look like a selected one.
        if let Some(first) = &one {
            let battery = if let Some(pc) = case {
                format!("Наушники {first}   Футляр ≈{pc}%")
            } else {
                format!("Заряд {first}")
            };
            caption(c, &battery, 268, small, colors.secondary);
            caption(c, &view.line, 294, font, colors.accent)
        } else {
            caption(c, &view.line, 282, font, colors.accent)
        }
    } else if view.connect || controls {
        let muted = controls && view.level.is_some_and(|(_, m)| m);
        let line = match (&one, case) {
            (Some(first), Some(second)) => format!("Наушники {first}   Футляр ≈{second}%"),
            (Some(first), _) if muted => format!("{first}   ·   Без звука"),
            (Some(first), _) => format!("Заряд {first}"),
            _ if muted => "Без звука".into(),
            _ => view.line.clone(),
        };
        caption(
            c,
            &line,
            if view.connect { 257 } else { 263 },
            if case.is_some() { small } else { font },
            colors.secondary,
        );
        if view.connect {
            c.text(
                "Подключить",
                52,
                274,
                226,
                38,
                17,
                true,
                colors.on_accent,
                DT_CENTER,
            );
        } else if let Some((level, _)) = view.level {
            c.text(
                &format!("{level}"),
                267,
                280,
                37,
                26,
                font,
                true,
                fg,
                DT_CENTER,
            );
        }
    } else if let (Some(value), Some(pc)) = (&one, case) {
        for (cx, amount, power, label) in [
            (116, value.clone(), power, "Наушники"),
            (214, format!("≈{pc}%"), Some(pc), "Футляр"),
        ] {
            badge(c, cx, 261, power, dark);
            c.text(&amount, cx - 44, 274, 88, 21, font, false, fg, DT_CENTER);
            c.text(
                label,
                cx - 47,
                294,
                94,
                18,
                small,
                false,
                colors.secondary,
                DT_CENTER,
            );
        }
    } else {
        let detail = mode
            .map(Mode::label)
            .or_else(|| (one.is_some() && view.level.is_none()).then_some(view.line.as_str()));
        let text = one.as_deref().unwrap_or(&view.line);
        let offset = if detail.is_some() { -8 } else { 0 };
        badge(c, 165, 269 + offset, power, dark);
        caption(c, text, 294 + offset, font, fg);
        if let Some(extra) = detail {
            caption(c, extra, 305, small, colors.secondary)
        }
    }
    unsafe {
        GdiFlush();
    }
    // GDI clears alpha on text. Text is confined to the opaque face.
    for p in c.pixels() {
        if *p != 0 && *p >> 24 == 0 {
            *p |= 0xff000000;
        }
    }
}

pub(super) fn draw(
    view: &Card,
    kind: Kind,
    dpi: u32,
    ms: u64,
    colors: &Palette,
    backdrop: &mut Backdrop,
) -> Option<Canvas> {
    let (w, h) = view.size();
    let mut c = Canvas::new(w, h, dpi.clamp(1, 336))?;
    let dark = colors.ink > 0x808080;
    let cacheable = c.pixels().len() <= 307_200;
    if !cacheable || !backdrop.reuse(&mut c, view, dark) {
        paint_face(&mut c, view, kind, colors, backdrop, dark);
        if cacheable {
            backdrop.save(&mut c, view, dark);
        }
    }
    let width = c.width as usize;
    let edge = if view.connect { 152 } else { 163 };
    let mid = if view.connect {
        161
    } else {
        match kind {
            Kind::Buds => 161,
            Kind::Mini => 167,
            Kind::Tower => 168,
            _ => 169,
        }
    };
    let size = super::px(edge, c.dpi) as usize;
    let y = (super::px(mid, c.dpi) as usize).saturating_sub(size / 2);
    mesh::render_cached(
        c.pixels(),
        width,
        ((width - size) / 2, y, size),
        kind,
        view.appearance,
        ms as f32 * 0.001,
        &mut backdrop.mesh,
    );
    Some(c)
}
