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
