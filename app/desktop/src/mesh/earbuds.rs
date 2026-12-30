//! Earbuds, the hinge and the two halves of the charging case in one coordinate system.
use super::*;
impl Scene {
    // Horizontal sections of the case form a racetrack, with a long, gently
    // bowed front and semicircular ends. The rear hinge is common to both halves.
    pub(super) fn case_body(
        &mut self,
        p: V,
        axis: V,
        across: V,
        half: f32,
        rings: &[(f32, f32, f32)],
        finish: Finish,
    ) {
        let n = rings.len() - 1;
        self.patch(72, n, finish, &|u, v| {
            let a = u * TAU;
            let x = cos(a);
            let (height, inset, depth) = rings[(v * n as f32 + 0.5) as usize];
            let radius = depth.min(half - inset);
            let flat = (half - inset - radius) * x / root(x * x + 0.009);
            p + axis * height + across * (sin(a) * depth) + X * (radius * x + flat)
        });
    }
    pub(super) fn cradle(&mut self, p: V, out: V, across: V, half: f32, lid: bool) {
        let opening = |u: f32, v: f32| {
            let a = (v - 0.5) * PI;
            let width = half - 23.6 + 23.2 * cos(a);
            let x = (2. * u - 1.) * width;
            let z = 23.2 * sin(a);
            let dx = x.abs() - half * 0.53;
            let w = if lid { half * 0.399 } else { half * 0.35 };
            let q = unit(1. - sq(dx / w) - sq((z - 0.19 * dx) / 16.4));
            (x, z, root(q))
        };
        self.surface(
            62,
            29,
            Finish::Porcelain,
            &|u, v| {
                let (x, z, q) = opening(u, v);
                p + X * x + across * z - out * (10.4 * q)
            },
            &|u, v| {
                let (_, _, q) = opening(u, v);
                let lip = if lid {
                    0.071 * sq(unit(1. - (q - 0.38).abs() * 3.))
                } else {
                    0.
                };
                1. - q * if lid { 0.122 } else { 0.42 } - lip
            },
        );
        for s in [-1., 1.] {
            if !lid {
                let center = p + X * (s * half * 0.535) - out * 10.15;
                self.oval(center, X * 9., out * 2., across * 8.3, Finish::Mesh)
            }
        }
    }
}
// Only the motion of the joints stays in the player. Model data
// supplies the case width, part origins, profiles and materials.
pub(super) fn joints(t: f32, half: f32, long: bool, pro: bool) -> [V; 18] {
    let lid = smooth((t - 0.12) / 0.62) * 1.765;
    let drop = smooth((t - 0.25) / 1.26);
    let p = V(0., 15. - 27.2 * drop, 0.);
    let hinge = p - Z * 22.84 + Y * 0.16;
    let zz = Z * cos(lid) + Y * sin(lid);
    let yy = Y * cos(lid) - Z * sin(lid);
    let cap = hinge + zz * 22.84 + yy * 0.13;

    let mut v = [V::default(); 18];
    v[..8].copy_from_slice(&[X, Y, Z, p, hinge, zz, yy, cap]);
    for s in [-1., 1.] {
        let lift = smooth((t - 0.57 + 0.047 * s) / 0.97);
        let turn = smooth((t - 0.95 + 0.04 * s) / 0.77);
        let yaw = if pro {
            0.24 + turn * (0.365 + 0.125 * sin(turn * PI))
        } else {
            0.16 + turn * 0.35
        };
        let roll = if pro {
            0.11 + 0.415 * turn
        } else {
            0.24 * turn
        };
        let front = V(s * sin(yaw), 0., cos(yaw));
        let radial = V(s * cos(yaw), 0., -sin(yaw));
        let axis = radial * cos(roll) + Y * sin(roll);
        let up = Y * cos(roll) - radial * sin(roll);
        let sep = half * 0.555 + if long { 6.9 * lift } else { 0.27 * lift };
        let head = p + X * (s * sep) + Y * (4.45 + 71.8 * lift) + Z * (2. + 5. * lift);
        let arm = head + radial * (if pro { 0.4 } else { 5.5 });

        let index = if s < 0. { 8 } else { 13 };
        v[index..index + 5].copy_from_slice(&[arm, head, axis, front, up]);
    }
    v
}

// Authoring only. Each point is a short linear combination of joint
// positions. No programs or formulas are loaded from a model file.
#[cfg(any(test, target_arch = "wasm32"))]
mod parts {
    use super::super::{
        bake::{Point as V, Recorder},
        Appearance, Finish,
    };
    const X: V = V::axis(0);
    const Y: V = V::axis(1);
    const Z: V = V::axis(2);
    impl Recorder {
        pub(in super::super) fn pods(&mut self, appearance: Appearance) {
            use Finish::*;
            let long = appearance == Appearance::LongStem;
            let pro = !matches!(appearance, Appearance::OpenFit | Appearance::LongStem);
            let half = if long {
                47.
            } else if pro {
                64.
            } else {
                58.
            };
            let bottom = if long { 79. } else { 64. };

            self.half = half;
            let p = V::axis(3);
            let hinge = V::axis(4);
            let zz = V::axis(5);
            let yy = V::axis(6);
            let cap = V::axis(7);
            let lip = if long { 15. } else { 27. };
            self.case_body(
                p,
                Y,
                Z,
                half,
                &[
                    (-bottom, half - 0.02, 0.02),
                    (-bottom + 0.23, lip * 0.92, 4.),
                    (-bottom + 1.15, lip * 0.75, 8.6),
                    (-bottom + 3.55, lip * 0.54, 13.5),
                    (-bottom + 7.95, lip * 0.32, 17.8),
                    (-bottom + 13.2, lip * 0.15, 20.9),
                    (-bottom + 19., lip * 0.06, 22.32),
                    (-bottom + 26., lip * 0.015, 23.15),
                    (-bottom + 34., 0.26, 23.4),
                    (-5., 0., 23.55),
                    (-1., 0., 23.56),
                    (-0.3, 0.19, 23.29),
                    (0., 0.38, 23.23),
                ],
                Gloss,
            );
            self.cradle(p, Y, Z, half, false);
            self.case_body(
                cap,
                yy,
                zz,
                half,
                &[(-0.29, 0.79, 22.85), (0.2, 0.79, 22.85)],
                Engraved,
            );
            self.case_body(
                cap,
                yy,
                zz,
                half,
                &[
                    (0., 0.38, 23.23),
                    (0.42, 0.16, 23.37),
                    (1., 0., 23.53),
                    (5., 0.15, 23.45),
                    (9., 0.53, 23.12),
                    (15., 1.94, 21.94),
                    (20., 4.46, 19.88),
                    (25., 8.6, 16.7),
                    (29., 14.25, 11.6),
                    (31.15, 20.45, 6.15),
                    (31.63, 25.3, 2.8),
                    (31.85, half - 0.02, 0.02),
                ],
                Gloss,
            );
            self.cradle(cap, yy * (-1.), zz, half, true);
            // Three coaxial hinge leaves keep the inner plate and rim together.
            let latch = half * 0.425;
            self.pipe(hinge - X * latch, hinge + X * latch, 2.55, Engraved);
            self.pipe(
                hinge - X * (latch * 0.63),
                hinge + X * (latch * 0.63),
                2.84,
                Satin,
            );
            self.oval(
                hinge + Z * 1.3 - Y * 1.86,
                X * latch,
                Y * 1.81,
                Z * 1.79,
                Engraved,
            );
            self.shells(
                hinge + zz * 1.6 - yy * 0.1,
                X,
                zz,
                yy,
                &[
                    (-0.65, latch, 1.42),
                    (-0.61, latch * 0.96, 2.4),
                    (-0.47, 0.03, 0.03),
                ],
                Satin,
                true,
            );
            self.oval(
                p + Z * 23.64 - Y * 16.25,
                X * 1.51,
                Y * 1.51,
                Z * 0.27,
                Engraved,
            );
            self.oval(
                p + Z * 23.88 - Y * 16.25,
                X * 1.15,
                Y * 1.15,
                Z * 0.21,
                Green,
            );
            if !long {
                self.oval(
                    p + Z * 23.43 - Y * 0.65,
                    X * 25.,
                    Y * 2.35,
                    Z * 0.31,
                    Porcelain,
                );
            }

            for (s, index) in [(-1., 8), (1., 13)] {
                let arm = V::axis(index);
                let head = V::axis(index + 1);
                let axis = V::axis(index + 2);
                let front = V::axis(index + 3);
                let up = V::axis(index + 4);
                let end = if long {
                    62.
                } else if pro {
                    48.
                } else {
                    50.
                };
                self.pod_stem(arm, end, s, pro);
                if pro {
                    self.pro_head(head, axis, front, up)
                } else {
                    self.classic_head(head, axis, front, up, long)
                }
            }
        }
        fn pod_stem(&mut self, arm: V, end: f32, side: f32, pro: bool) {
            use Finish::*;
            let radius = if pro { 5.65 } else { 5.4 };
            self.shells(
                arm,
                X,
                Z,
                Y,
                &[
                    (-end + 1.2, radius - 0.7, radius - 0.7),
                    (-end + 1.8, radius, radius),
                    (-end + 5., radius + 0.03, radius + 0.12),
                    (-20., radius + 0.15, radius + 0.19),
                    (-16., radius + 0.2, radius + 0.36),
                    (-13., radius + 0.55, radius + 0.83),
                    (-9., radius + 1.8, radius + 1.94),
                    (-4., radius + 2.2, radius + 2.1),
                ],
                White,
                false,
            );
            self.shells(
                arm,
                X,
                Z,
                Y,
                &[
                    (-end + 1.84, radius - 0.06, radius - 0.06),
                    (-end + 1.3, radius - 0.34, radius - 0.34),
                    (-end + 0.46, radius - 1.02, radius - 1.02),
                    (-end, radius - 2., radius - 2.),
                    (-end, 0.1, 0.1),
                ],
                Chrome,
                false,
            );
            // Small identification marks are part of the curved stem.
            let p = arm - Y * (end - 10.) + Z * (radius + 0.16);
            self.pipe(
                p - X * 0.82 - Y * 1.48,
                p - X * 0.82 + Y * 1.48,
                0.21,
                Engraved,
            );
            if side < 0. {
                self.pipe(
                    p - X * 0.89 - Y * 1.48,
                    p + X * 0.87 - Y * 1.48,
                    0.21,
                    Engraved,
                );
            } else {
                self.pipe(
                    p - X * 0.88 + Y * 1.4,
                    p + X * 0.5 + Y * 1.4,
                    0.21,
                    Engraved,
                );
                self.pipe(p - X * 0.82, p + X * 0.6, 0.21, Engraved);
                self.pipe(p + X * 0.59, p + X * 0.59 + Y * 1.39, 0.21, Engraved);
                self.pipe(p, p + X * 0.85 - Y * 1.57, 0.21, Engraved);
            }
        }
        fn pro_head(&mut self, p: V, axis: V, front: V, up: V) {
            use Finish::*;
            self.shells(
                p,
                front,
                up,
                axis,
                &[
                    (-15., 10.45, 10.79),
                    (-13., 12.14, 12.4),
                    (-10., 13.94, 14.32),
                    (-5., 15.39, 15.42),
                    (0., 15.94, 15.96),
                    (4., 15.6, 15.72),
                    (9., 14.58, 14.47),
                    (13.1, 12.55, 12.1),
                    (16.15, 9., 9.1),
                    (17.91, 5.4, 5.33),
                    (18.6, 0.04, 0.04),
                ],
                White,
                false,
            );
            let joint = p - axis * 15.34;
            self.pipe(joint - axis * 1.6, joint + axis * 1.1, 9.89, Port);
            // A thin bell, rolled lip and darker recessed opening.
            self.shells(
                joint,
                front,
                up,
                axis,
                &[
                    (-0.28, 10.87, 11.5),
                    (-0.45, 12.43, 12.82),
                    (-0.79, 12.79, 13.15),
                    (-3.24, 12.75, 13.08),
                    (-6., 12.07, 12.51),
                    (-8.4, 11.12, 11.58),
                    (-11., 9.01, 9.42),
                    (-12.37, 7.12, 7.57),
                    (-12.7, 5.86, 6.31),
                    (-12.22, 4.8, 5.4),
                ],
                Silicone,
                false,
            );
            self.shells(
                joint,
                front,
                up,
                axis,
                &[
                    (-12.23, 4.85, 5.41),
                    (-11.62, 4.51, 5.14),
                    (-9., 4.42, 5.1),
                    (-4., 3.95, 4.53),
                    (-4., 0.1, 0.1),
                ],
                Engraved,
                false,
            );
            self.oval(
                joint - axis * 5.8,
                front * 4.19,
                up * 4.71,
                axis * 0.3,
                Port,
            );
            // Capsule-shaped grille follows the long axis of the earpiece.
            let vent = p + axis * 0.1 + front * 15.5 + up * 1.37;
            self.shells(
                vent,
                up,
                front,
                axis,
                &[
                    (-5.41, 0.01, 0.01),
                    (-5.17, 1.33, 0.64),
                    (-4.39, 2.22, 1.0),
                    (-3.25, 2.71, 1.17),
                    (2.91, 2.71, 1.19),
                    (4.08, 2.46, 1.1),
                    (5.06, 1.51, 0.77),
                    (5.38, 0.03, 0.02),
                ],
                Hole,
                false,
            );
            self.oval(
                p + axis * 5. + up * 15.14 - front * 1.7,
                front * 1.55,
                up * 0.67,
                axis * 4.8,
                Port,
            );
        }
        fn classic_head(&mut self, p: V, axis: V, front: V, up: V, long: bool) {
            use Finish::*;
            let r = if long { 13.48 } else { 15.55 };
            self.shells(
                p,
                front,
                up,
                axis,
                &[
                    (-17.25, 0.1, 0.1),
                    (-16.98, 6.45, 8.41),
                    (-15., 9.15, 11.31),
                    (-10.2, 11.6, 13.66),
                    (-5.2, r * 0.97, r * 1.03),
                    (1.2, r, r * 1.04),
                    (6., r * 0.9, r * 0.95),
                    (11.14, r * 0.66, r * 0.64),
                    (14.37, r * 0.4, r * 0.36),
                    (15.56, 0.02, 0.02),
                ],
                White,
                false,
            );
            self.oval(p - axis * 16.84, front * 5.02, up * 7.21, axis * 1.15, Mesh);
            self.oval(
                p + front * (r - 1.22) - axis * 6. + up * 3.,
                axis * 2.,
                up * 3.,
                front * 1.34,
                Hole,
            );
            if !long {
                self.oval(
                    p + front * (r - 0.68) + axis * 3. + up * 2.,
                    up * 2.48,
                    axis * 4.83,
                    front * 1.22,
                    Port,
                )
            }
        }
    }
}
