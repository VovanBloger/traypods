//! Procedural artwork at the monitor's native pixel scale. Shapes are
//! evaluated only when a card is rendered. No image decoder or texture cache.
use crate::devices::Kind;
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
fn el(x: f32, y: f32, w: f32, h: f32) -> f32 {
    (sqrt(sq(x / w) + sq(y / h)) - 1.) * w.min(h)
}
fn dot(x: f32, y: f32, r: f32) -> f32 {
    sqrt(x * x + y * y) - r
}
#[inline]
fn coat(c: &mut C, d: f32, target: C, aa: f32) {
    if d < aa {
        *c = mix(*c, target, 0.5 - d / aa)
    }
}
fn metal(x: f32) -> C {
    let mut c = mix(0x858793, 0x353845, x);
    c = mix(c, 0xffffff, 1. - (x - 0.19).abs() * 4.1);
    c = mix(c, 0x262735, 1. - (x - 0.65).abs() * 3.);
    mix(c, 0xededff, sat((x - 0.83) * 7.))
}
fn headphones(c: &mut C, x: f32, y: f32, white: bool, yaw: f32, aa: f32) {
    let ax = x.abs();
    let side = if x < 0. { -1. } else { 1. };
    let far = side * yaw;
    // Perforated canopy, rubber outer moulding and telescoping metal arms.
    if y < 2. {
        let z = y + 17. + 2. * yaw * x / 60.;
        let d = el(x, z.min(0.), 57., 57.);
        let mesh = el(x, z.min(0.), 52., 44.);
        if d < 0. && mesh > 0. && y < -19. {
            let line = if ((x * 1.3) as i32 + (z * 1.7) as i32) & 1 == 0 {
                0.42
            } else {
                0.
            };
            *c = if white {
                mix(0xbdc0cd, 0xf9f8ff, line)
            } else {
                mix(0x30323f, 0x585966, line)
            }
        }
        let base = if white { 0xe4e6f1 } else { 0x484958 };
        coat(
            c,
            d.abs() - 3.4,
            mix(base, 0x10101c, if white { 0.09 } else { 0.34 }),
            aa,
        );
        coat(c, (d - 0.6).abs() - 2.1, mix(base, 0xffffff, 0.08), aa);
        coat(c, (d - 2.7).abs() - 0.38, mix(base, 0xf2f2ff, 0.4), aa);
        if y > -27. {
            let s = ax - 56.8;
            coat(c, rr(s, y + 11., 2.4, 12., 1.2), metal((s + 2.4) / 4.8), aa);
            coat(
                c,
                rr(s, y + 23., 3.9, 4.2, 1.9),
                mix(base, 0x161320, 0.14),
                aa,
            );
        }
    }
    // Each earcup has a separate perspective, cushion, gasket and bevel.
    let dy = y - 29. - far * 2.;
    if dy.abs() > 47. {
        return;
    }
    let u = (ax - 51. + dy * 0.18 + far * 5.) / (1. + far * 0.16);
    let v = dy + (ax - 51.) * 0.17;
    let w = 14.5 + far * 5.;
    let du = u + w + 1.5;
    let foam = if white { 0xa7a6b1 } else { 0x22232f };
    let pad = rr(du, v, 10.8, 35., 10.5);
    let grain = if ((du * 2.2 + v * 1.8) as i32) & 1 == 0 {
        0.028
    } else {
        0.
    };
    coat(c, pad, mix(foam, 0x060713, 0.53), aa);
    coat(
        c,
        pad + 1.,
        mix(
            mix(foam, 0x010208, 0.36 * sat(du / 12. + 0.15)),
            0xffffff,
            0.1 * sat(1. - (du + 6.).abs() / 5.) + grain,
        ),
        aa,
    );
    coat(
        c,
        pad.abs() - 0.32,
        if white { 0xf6f5ff } else { 0x585764 },
        aa,
    );
    let seam = rr(u + 3.2, v, w + 4., 37., (w + 3.).min(18.));
    coat(c, seam, if white { 0x9898a8 } else { 0x171824 }, aa);
    let d = rr(u, v, w + 3., 37.5, (w + 2.4).min(18.));
    let highlight = sat(1. - (u * 0.042 + v * 0.011 + 0.25).abs());
    let rim = mix(
        if white { 0xcdcee4 } else { 0x4b4c5c },
        0xf8f9ff,
        0.6 * highlight,
    );
    coat(c, d, rim, aa);
    let t = sat((v + 36.) / 72.);
    let shade = if white {
        mix(0xffffff, 0xb4b6d2, t)
    } else {
        mix(0x666879, 0x252637, t)
    };
    let mut face = mix(shade, 0x090c1b, sat((u + 1.) / (w + 4.)) * 0.29);
    face = mix(
        face,
        0xdce2ff,
        sq(highlight) * if white { 0.4 } else { 0.155 },
    );
    face = mix(
        face,
        if white { 0x7f7e97 } else { 0x111020 },
        sat((d + 5.) / 5.) * 0.46,
    );
    coat(c, d + 0.92, face, aa);
    if side > 0. {
        if !white {
            let button = rr(u - 2., v + 37.5, 4.7, 2., 1.);
            coat(c, button, metal((u + 3.) / 10.), aa);
            coat(c, rr(u - 2., v + 38.4, 4.5, 0.65, 0.4), 0xd4d6e0, aa);
            coat(c, rr(u - 10., v + 26., 2.4, 0.7, 0.68), 0x181927, aa);
        } else {
            let logo = (u - 1.).abs();
            if logo < 7. && v.abs() < 7. && (v - 5. + logo * 1.55).abs() < 2.2 {
                *c = 0x825cd1;
            }
        }
    }
    coat(
        c,
        rr(u - 9., v - 24., 0.64, 3.5, 0.62),
        if white { 0x73748b } else { 0x10111c },
        aa,
    );
}
fn buds(c: &mut C, x: f32, y: f32, yaw: f32, aa: f32) {
    let s = if x < 0. { -1. } else { 1. };
    let x = x.abs() - 38. - yaw * s * 5.;
    let y = y + yaw * s * 5.;
    let u = x + y * 0.2;
    let v = y - x * 0.2;
    let stem = rr(u - 6., v - 20., 8.4, 34., 7.);
    coat(c, stem, mix(0xfbfaff, 0x7c7b96, sat((u - 7.) * 0.12)), aa);
    coat(c, rr(u - 6., v - 50., 4.2, 1.4, 1.3), 0x68677c, aa);
    let ear = el(u + 16., v + 22., 15., 17.);
    coat(c, ear, mix(0xfbfaff, 0x928fa6, (v + 37.) / 29.), aa);
    let shell = el(u, v + 18., 20.3, 24.4);
    coat(
        c,
        shell,
        mix(
            0xfefefe,
            0x8685a1,
            sat((u + v + 14.) / 42.) + 0.18 * sat((shell + 4.) / 4.),
        ),
        aa,
    );
    coat(c, rr(u - 7., v + 22., 4., 9., 3.9), 0x272633, aa);
    coat(c, dot(u - 4., v + 6., 1.65), 0x242433, aa);
}
fn speaker(c: &mut C, x: f32, y: f32, k: Kind, yaw: f32, aa: f32) {
    if k == Kind::Mini {
        let d = el(x, y - y.clamp(-22., 23.), 62., 16.);
        if d < 0. {
            let thread = if ((x + y * 1.5) as i32 % 3 == 0) || ((x - y * 1.5) as i32 % 3 == 0) {
                0.07
            } else {
                0.
            };
            *c = mix(
                0xf8f9ff,
                0x83829a,
                sq(x / 70.) + thread + sat((d + 2.) / 2.) * 0.12,
            )
        }
        let top = el(x, y + 22., 62., 16.);
        coat(c, top, 0xc9c6e4, aa);
        coat(c, top + 1.5, 0x986eff, aa);
        coat(c, top + 2.5, 0xebeaf8, aa);
        for i in -2i32..=2 {
            let h = [5., 10., 6., 9., 3.][(i + 2) as usize];
            coat(
                c,
                rr(x - i as f32 * 7. - yaw * 7., y - 10., 1.65, h, 1.6),
                0x6632db,
                aa,
            );
        }
    } else {
        let tower = k == Kind::Tower;
        let d = rr(x, y, 42., 61., 10.);
        coat(c, d, mix(0x8788a5, 0x242438, (y + 60.) / 120.), aa);
        let shade = mix(
            if tower { 0x202542 } else { 0x525368 },
            0x0b0c17,
            sat(0.2 + x / 90. + y / 240.),
        );
        coat(c, d + 1., shade, aa);
        if tower {
            let z = rr(x, y + 51., 40., 9., 8.);
            coat(c, z, 0x1a1b2e, aa);
            coat(c, el(x - yaw * 6., y + 52., 20., 5.), 0x9466f9, aa);
            coat(c, el(x - yaw * 6., y + 52., 17., 3.6), 0x232238, aa);
            for i in -3i32..=3 {
                coat(
                    c,
                    rr(
                        x - i as f32 * 5.,
                        y + 5.,
                        0.8,
                        9. - i.abs() as f32 * 1.9,
                        0.8,
                    ),
                    0xe5dfff,
                    aa,
                );
            }
        } else {
            for (cy, r) in [(-29., 12.), (17., 26.)] {
                let a = dot(x, y - cy, r);
                coat(c, a, 0x9392a9, aa);
                coat(c, a + 1., 0x11121e, aa);
                coat(
                    c,
                    a + 3.,
                    mix(0x161725, 0x696c83, (y - cy + r) / (2. * r)),
                    aa,
                );
                coat(c, a + r * 0.55, 0x111220, aa);
            }
        }
    }
}
pub fn paint(c: &mut C, kind: Kind, x: f32, y: f32, yaw: f32, aa: f32) {
    if x.abs() > 94. || y.abs() > 83. {
        return;
    }
    let sy = match kind {
        Kind::Mini => 52.,
        Kind::Buds => 62.,
        _ => 68.,
    };
    let shadow = sat(1. - sq(x / 73.) - sq((y - sy) / 9.));
    *c = mix(*c, 0x070812, 0.65 * shadow);
    match kind {
        Kind::Max | Kind::Phones => headphones(c, x, y, kind == Kind::Phones, yaw, aa),
        Kind::Buds => buds(c, x, y, yaw, aa),
        Kind::Mini => speaker(c, x * 0.83, (y - 4.) * 0.83, kind, yaw, aa),
        _ => speaker(c, x, y, kind, yaw, aa),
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
