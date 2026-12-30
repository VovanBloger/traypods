//! One short-lived, expanding volume control. Geometry and input share
//! the same openness, including while another key repeat arrives.
use super::{product::Arc, Canvas, Card, Kind};
use crate::{
    art::{mix, premul, sqrt},
    mesh,
    placement::{rise, smooth},
};
use windows_sys::Win32::Graphics::Gdi::{GdiFlush, DT_CENTER, DT_LEFT};

pub const SIZE: (i32, i32) = (348, 98);
pub const OUT: u64 = 280;
const BG: u32 = 0x080809;
const TINT: u32 = 0x90c5f4;
const CX: f32 = 174.;
const CY: f32 = 49.;

pub fn opening(elapsed: u64, remaining: u64) -> f32 {
    let growing = 1. - rise((elapsed.saturating_sub(65)) as f32 / 385.);
    growing.min(smooth(
        remaining.saturating_sub(58) as f32 / (OUT - 58) as f32,
    ))
}
pub fn opacity(elapsed: u64, remaining: u64) -> u8 {
    (255. * smooth((elapsed as f32 / 90.).min(remaining as f32 / 74.)) + 0.5) as u8
}
pub fn track(k: f32) -> Option<(i32, i32, i32)> {
    // The inner controls are not interactive until they have appeared.
    if k < 0.65 {
        return None;
    }
    let half = 54. + 108. * k;
    Some((
        (CX - half + 79.5) as i32,
        (CX + half - 26. - 13. * k - 15.5 - 4.5 * k - 21.5) as i32,
        62,
    ))
}
fn norm(x: f32, y: f32) -> f32 {
    sqrt(x * x + y * y)
}
pub fn draw(
    view: &Card,
    kind: Kind,
    dpi: u32,
    ms: u64,
    k: f32,
    playback: &mut mesh::Playback,
) -> Option<Canvas> {
    let mut c = Canvas::new(SIZE.0, SIZE.1, dpi.clamp(1, 336))?;
    let (value, muted) = view.level?;
    let width = c.width as usize;
    let aa = 96. / c.dpi as f32;
    let half = 54. + 108. * k;
    let r = 24.5 + 12.5 * k;
    let left = CX - half;
    let icon = left + 27. + 13. * k;
    let center = CX + half - 26. - 13. * k;
    let percent = value.min(100);
    let arc = Arc::new(15.5 + 4.5 * k, 1.27 + 0.36 * k, percent);
    let stroke = if muted { 0xa4a6ad } else { TINT };
    let inner = smooth((k - 0.55) / 0.43);
    let blend = |d: f32| (0.5 - d / aa).clamp(0., 1.);
    let path = track(k);
    for (row, chunk) in c.pixels().chunks_mut(width).enumerate() {
        let y = (row as f32 + 0.5) * aa;
        let dy = y - CY;
        for (col, p) in chunk.iter_mut().enumerate() {
            let x = (col as f32 + 0.5) * aa;
            let dx = ((x - CX).abs() - (half - r)).max(0.);
            let d = norm(dx, dy) - r;
            if d >= -aa {
                let shade = (1. - (norm(dx, dy - 3.) - r).max(0.) / 9.).max(0.);
                let edge = blend(d);
                *p = premul(BG, edge + (1. - edge) * 0.35 * shade * shade);
                continue;
            }
            let mut rgb = BG;
            if (x - center).abs() < 24. {
                arc.paint(
                    &mut rgb,
                    x - center,
                    dy,
                    aa,
                    if muted { 0x343438 } else { 0x263442 },
                    stroke,
                );
            }
            if let Some((a, b, ty)) = path {
                let (a, b, sy) = (a as f32, b as f32, y - ty as f32);
                if sy.abs() < 9. && x > a - 10. && x < b + 10. {
                    let knob = a + (b - a) * percent as f32 * 0.01;
                    let line = |stop: f32| blend(norm(x - x.clamp(a, stop), sy) - 2.60) * inner;
                    rgb = mix(rgb, 0x3c3d42, line(b));
                    if percent != 0 {
                        rgb = mix(rgb, stroke, line(knob));
                    }
                    rgb = mix(
                        rgb,
                        0x151619,
                        blend(norm(x - knob, sy - 0.6) - 6.8) * inner * 0.7,
                    );
                    rgb = mix(rgb, 0xffffff, blend(norm(x - knob, sy) - 6.15) * inner);
                }
            }
            *p = 0xff000000 | rgb;
        }
    }
    let edge = ((38. + 20. * k) / aa + 0.5) as usize;
    let x = (icon / aa + 0.5) as usize;
    let y = (CY / aa + 0.5) as usize;
    // For a short adjustment use the front-facing portion of the longer
    // product animation. The Max rotates continuously across key repeats.
    let t = ms as f32 * 0.001;
    let phase = match kind {
        Kind::Max => t + 0.018,
        Kind::Buds => t + 1.84,
        Kind::Phones => t + 2.10,
        _ => t + 1.21,
    };
    mesh::render_cached(
        c.pixels(),
        width,
        (x.saturating_sub(edge / 2), y.saturating_sub(edge / 2), edge),
        kind,
        view.appearance,
        phase,
        playback,
    );
    if let Some((a, b, _)) = path {
        c.text(
            if muted {
                "Без звука"
            } else {
                &view.title
            },
            a,
            24,
            b - a + 2,
            24,
            15,
            true,
            mix(BG, 0xf8f8fa, inner),
            DT_LEFT,
        );
    }
    let font = if percent == 100 { 12 } else { 14 } + (2. * k + 0.5) as i32;
    c.text(
        &format!("{percent}"),
        (center + 0.5) as i32 - 16,
        35,
        32,
        28,
        font,
        true,
        stroke,
        DT_CENTER,
    );
    unsafe {
        GdiFlush();
    }
    for p in c.pixels() {
        if *p != 0 && *p >> 24 == 0 {
            *p |= 0xff000000
        }
    }
    Some(c)
}
