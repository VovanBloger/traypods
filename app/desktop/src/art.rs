//! Procedural artwork at the monitor's native pixel scale. Shapes are
//! evaluated only when a card is rendered. No image decoder or texture cache.
type C = u32;
#[inline]
fn sat(x: f32) -> f32 {
    x.clamp(0., 1.)
}
#[inline]
fn sq(x: f32) -> f32 {
    x * x
}
#[inline]
pub(crate) fn sqrt(x: f32) -> f32 {
    unsafe {
        use core::arch::x86_64::*;
        _mm_cvtss_f32(_mm_sqrt_ss(_mm_set_ss(x.max(0.))))
    }
}
#[inline]
pub fn mix(a: C, b: C, t: f32) -> C {
    let f = (sat(t) * 256.) as u32;
    let rb = ((a & 0xff00ff) * (256 - f) + (b & 0xff00ff) * f) >> 8;
    let g = ((a & 0xff00) * (256 - f) + (b & 0xff00) * f) >> 8;
    (rb & 0xff00ff) | (g & 0xff00)
}
#[inline]
pub fn premul(c: C, a: f32) -> C {
    let n = (sat(a) * 255. + 0.5) as u32;
    (n << 24) | mix(0, c, n as f32 / 255.)
}
#[inline]
fn rr(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let u = x.abs() - w + r;
    let v = y.abs() - h + r;
    sqrt(sq(u.max(0.)) + sq(v.max(0.))) + u.max(v).min(0.) - r
}
#[inline]
#[cfg(feature = "airpods-controls")]
fn el(x: f32, y: f32, w: f32, h: f32) -> f32 {
    (sqrt(sq(x / w) + sq(y / h)) - 1.) * w.min(h)
}
#[cfg(feature = "airpods-controls")]
fn dot(x: f32, y: f32, r: f32) -> f32 {
    sqrt(x * x + y * y) - r
}

/// Listening-mode artwork in an 18-DIP square. The body and the halo use
/// distinct coverage so a dim halo is still visible against either theme.
#[cfg(feature = "airpods-controls")]
pub(crate) fn listening(pixels: &mut [u32], n: usize, ink: C, mode: crate::noise::Mode) {
    use crate::noise::Mode;
    let aa = 18.0 / n as f32;
    let coverage = |d: f32| sat(0.5 - d / aa);
    for (i, pixel) in pixels.iter_mut().enumerate() {
        let x = ((i % n) as f32 * aa + aa * 0.5 - 9.).abs();
        let y = (i / n) as f32 * aa + aa * 0.5;
        let head = el(x, y - 6.92, 3.09, 3.46);
        let shoulders = el(x, y - 17.89, 6.7, 6.08).max(rr(x, y - 14.68, 6.7, 3.1, 1.32));
        let dy = y - 6.92;
        let halo = if mode == Mode::Transparent {
            // Half the arc, mirrored. Round dots retain their spacing at 100%.
            let mut d: f32 = 18.;
            for (cx, cy) in [
                (0., -6.),
                (2.44, -5.48),
                (4.46, -4.01),
                (5.71, -1.85),
                (5.97, 0.63),
                (5.2, 3.),
            ] {
                d = d.min(dot(x - cx, dy - cy, 0.86));
            }
            coverage(d)
        } else {
            let d = if dy > x * 0.57735 {
                dot(x - 5.196, dy - 3., 0.7)
            } else {
                dot(x, dy, 6.).abs() - 0.7
            };
            coverage(d) * if mode == Mode::Off { 0.37 } else { 1.0 }
        };
        *pixel = premul(ink, coverage(head.min(shoulders)).max(halo));
    }
}
#[inline]
fn coat(c: &mut C, d: f32, target: C, aa: f32) {
    if d < aa {
        *c = mix(*c, target, 0.5 - d / aa)
    }
}
pub fn surface(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    aa: f32,
    colors: &crate::theme::Palette,
) -> C {
    let d = rr(x - w * 0.5, y - h * 0.5, w * 0.5, h * 0.5, r);
    if d >= aa {
        return 0;
    }
    let l = sat(1. - sq((x - w * 0.58) / (w * 0.75)) - sq((y - h * 0.45) / (h * 0.72)));
    let c = mix(
        mix(colors.top, colors.bottom, y / h),
        colors.glow,
        l * l * 0.48,
    );
    premul(
        mix(c, colors.secondary, sat(1. + d / aa) * 0.25),
        0.5 - d / aa,
    )
}
pub fn pill(c: &mut C, x: f32, y: f32, width: f32, height: f32, r: f32, fg: C, aa: f32) {
    coat(
        c,
        rr(x - width / 2., y - height / 2., width / 2., height / 2., r),
        fg,
        aa,
    )
}
