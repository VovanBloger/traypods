//! The same bounded primitives draw community models in the EXE and the
//! web preview. The data controls geometry and paint only, never timing.
use super::*;
use crate::model_file::{Look, Shape};

// Elapsed time, shared with the frame tests. The motion turns at 3140 ms.
pub(crate) const TURN_SECONDS: f32 = 3_140. / 1_000.;
fn pose(look: Look<'_>, t: f32) -> (f32, f32, f32) {
    let (sweep, tilt) = match look.model.family {
        Some(Shape::Phones) => (0.94, 0.075),
        Some(Shape::Buds) => (0.68, 0.12),
        _ => (0.62, 0.15),
    };
    let yaw =
        sweep * (0.77 - 1.77 * smooth(t / TURN_SECONDS) + 0.57 * smooth((t - TURN_SECONDS) / 2.26));
    let [x, y, z] = look.model.extent.map(f32::from);
    let radius = root(x * x + z * z);
    let fit = (90. / radius.max(y + radius * tilt)).min(2.15);
    (yaw, tilt, fit)
}

pub(super) fn camera(look: Look<'_>, t: f32, icon: bool) -> (f32, f32, f32) {
    if let Some(bytes) = &look.model.detail {
        return detail::camera(bytes, t, icon);
    }
    let (yaw, tilt, fit) = pose(look, t);
    if icon {
        (yaw, tilt, fit * 1.035)
    } else {
        (yaw, tilt, fit * (0.86 + 0.14 * smooth((t + 0.01) / 0.51)))
    }
}

impl Scene {
    pub(super) fn community(&mut self, look: Look<'_>) {
        if let Some(bytes) = &look.model.detail {
            detail::render(self, bytes, look.index as usize);
            return;
        }
        use Shape::*;
        let ink = look.model.finishes[look.index as usize]
            .rgb
            .map(Finish::Tint);
        for part in &look.model.parts {
            let [x, y, z, w, h, d, r] = part.a.map(f32::from);
            let c = ink[part.ink as usize];
            let p = V(x, y, z);
            match part.shape {
                Box => self.case(p, w * 0.5, h * 0.5, d * 0.5, r, c),
                Oval => self.oval(p, X * (w * 0.5), Y * (h * 0.5), Z * (d * 0.5), c),
                Cylinder => {
                    let (a, b, l) = (w * 0.5, d * 0.5, h * 0.5);
                    let r = (a.min(b) * 0.1).min(l * 0.4);
                    self.shells(
                        p,
                        X,
                        Z,
                        Y,
                        &[
                            (-l, 0.01, 0.01),
                            (-l, a - r, b - r),
                            (-l + r * 0.25, a - r * 0.25, b - r * 0.25),
                            (-l + r, a, b),
                            (l - r, a, b),
                            (l - r * 0.25, a - r * 0.25, b - r * 0.25),
                            (l, a - r, b - r),
                            (l, 0.01, 0.01),
                        ],
                        c,
                        false,
                    )
                }
                Rod => self.pipe(p, V(w, h, d), r, c),
                Driver => self.driver(p, w, c, ink[2]),
                Phones => self.cans(x * 0.5, y * 0.5, z, w * 0.5, ink),
                Buds => self.pair(x * 0.5, y * 0.5, z, ink),
            }
        }
    }

    pub(super) fn case(&mut self, p: V, w: f32, h: f32, d: f32, r: f32, paint: Finish) {
        let bevel = 2.4f32.min(0.35 * d).min(0.24 * w.min(h));
        // Seven points per corner. The gaps between arcs become the flat sides.
        self.patch(28, 7, paint, &|u, v| {
            let i = (u * 28. + 0.5) as usize;
            let corner = (i / 7) % 4;
            let angle = (corner as f32 + (i % 7) as f32 / 6.) * FRAC_PI_2;
            let (sx, sy) = [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)][corner];
            // At the transition from the last corner to the first, both
            // ends of a straight side used the same point on the centre
            // ring. A zero tangent darkened one triangle on a flat face.
            // Keep legacy packed assets pixel-identical.
            let cap_angle = if matches!(paint, Finish::Tint(_)) {
                u * TAU
            } else {
                angle
            };
            let (z, b) = match (v * 7. + 0.5) as usize {
                0 => return p + V(0.02 * cos(cap_angle), 0.02 * sin(cap_angle), -d),
                1 => (-d, bevel),
                2 => (-d + 0.26 * bevel, 0.26 * bevel),
                3 => (-d + bevel, 0.),
                4 => (d - bevel, 0.),
                5 => (d - 0.26 * bevel, 0.26 * bevel),
                6 => (d, bevel),
                _ => return p + V(0.02 * cos(cap_angle), 0.02 * sin(cap_angle), d),
            };
            let corner_r = (r - b).max(0.01);
            p + V(
                sx * (w - corner_r - b) + cos(angle) * corner_r,
                sy * (h - corner_r - b) + sin(angle) * corner_r,
                z,
            )
        })
    }

    pub(super) fn driver(&mut self, p: V, r: f32, trim: Finish, cone: Finish) {
        let ring = |z: f32, a: f32| (z * r, a * r, a * r);
        self.shells(
            p,
            X,
            Y,
            Z,
            &[
                ring(-0.035, 0.997),
                ring(0.05, 1.),
                ring(0.084, 0.975),
                ring(0.09, 0.925),
                ring(0.06, 0.90),
            ],
            trim,
            false,
        );
        self.shells(
            p,
            X,
            Y,
            Z,
            &[
                ring(0.06, 0.90),
                ring(0.096, 0.84),
                ring(0.104, 0.80),
                ring(0.08, 0.76),
                ring(0.046, 0.735),
                ring(0.015, 0.33),
                ring(0.02, 0.285),
            ],
            cone,
            false,
        );
        self.shells(
            p,
            X,
            Y,
            Z,
            &[
                ring(0.02, 0.285),
                ring(0.092, 0.245),
                ring(0.13, 0.145),
                ring(0.14, 0.),
            ],
            trim,
            false,
        );
    }

    pub(super) fn cans(&mut self, w: f32, h: f32, depth: f32, band: f32, ink: [Finish; 4]) {
        let [shell, yoke, pad, trim] = ink;
        let arc = |a: f32| V(62. * sin(a), 9. + 68. * cos(a), 0.);
        self.patch(60, 18, yoke, &|s, u| {
            let a = (s - 0.5) * 2.98;
            arc(a)
                + V(sin(a), cos(a), 0.) * ((4.3 + 3.5 * cos(a)) * cos(u * TAU))
                + Z * (band * sin(u * TAU))
        });
        for sign in [-1., 1.] {
            let out = V(sign * 0.986, -0.167, 0.);
            let up = V(sign * 0.167, 0.986, 0.);
            let center = V(sign * 51., -36., 0.);
            let joint = center + up * (h + 2.) + out * (depth * 0.33);
            self.pipe(arc(1.47 * sign), joint, 3.7, trim);
            self.oval(joint, X * 4.3, Y * 5.5, Z * 7.4, yoke);
            let ring = |x: f32, f: f32| (x, w * f, h * f);
            self.shells(
                center,
                Z,
                up,
                out,
                &[
                    ring(-1., 0.94),
                    ring(1., 0.995),
                    ring(3., 1.),
                    ring(depth * 0.58, 0.963),
                    ring(depth * 0.83, 0.861),
                    ring(depth * 0.96, 0.725),
                    ring(depth, 0.48),
                    ring(depth + 0.5, 0.0005),
                ],
                shell,
                false,
            );
            self.shells(
                center,
                Z,
                up,
                out,
                &[
                    ring(0.1, 0.993),
                    ring(0.8, 1.001),
                    ring(1.7, 1.001),
                    ring(2., 0.998),
                ],
                yoke,
                false,
            );
            self.shells(
                center,
                Z,
                up,
                out,
                &[
                    ring(-1., 0.905),
                    ring(-4., 0.988),
                    ring(-8., 1.),
                    ring(-16., 0.992),
                    ring(-21., 0.953),
                    ring(-23.6, 0.81),
                    ring(-22.4, 0.644),
                    ring(-18., 0.56),
                    ring(-7., 0.54),
                    ring(-3., 0.0005),
                ],
                pad,
                false,
            );
            self.oval(
                center + out * (depth - 0.3) + up * (h * 0.15),
                Z * 1.6,
                up * 1.6,
                out * 1.35,
                trim,
            )
        }
    }
    pub(super) fn pair(&mut self, w: f32, h: f32, stem: f32, ink: [Finish; 4]) {
        let [body, cap, tip, trim] = ink;
        for sign in [-1., 1.] {
            let p = V(sign * 36., stem * 0.5, 0.);
            let dir = V(sign * 0.86, 0., 0.51);
            let face = V(-0.51, 0., sign * 0.86);
            let down = V(sign * 0.16, -0.987, 0.);
            self.oval(p, X * w, Y * h, Z * (w * 0.94), body);
            self.oval(
                p + dir * (w * 0.61),
                face * (w * 0.77),
                Y * (h * 0.75),
                dir * (w * 0.50),
                cap,
            );
            self.oval(
                p - dir * (w * 0.93),
                face * (w * 0.53),
                Y * (h * 0.52),
                dir * (w * 0.56),
                tip,
            );
            self.oval(p + dir * (w * 1.115), face * 2., Y * 2., dir * 0.6, trim);
            if stem > 0. {
                let a = p + dir * (w * 0.59) + down * (h * 0.26);
                let b = a + down * (stem + h * 0.43);
                let r = w * 0.36;
                self.pipe(a, b, r, body);
                self.oval(b, face * r, dir * r, Y * (r * 0.68), trim)
            }
        }
    }
}

// A flat opaque background is intentional. This is the same compositing
// path and sample count as the device inside a Windows popup.
#[cfg(any(test, target_arch = "wasm32"))]
pub fn frame(pixels: &mut [u32], size: usize, look: Look<'_>, t: f32, background: u32) {
    let (yaw, tilt, fit) = camera(look, t, false);
    let mut scene = Scene::new(size * 2, yaw, tilt, fit);
    scene.community(look);
    pixels.fill(background);
    scene.composite(pixels, size, 0, 0, size, 2);
}
