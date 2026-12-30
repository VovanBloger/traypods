//! ARDOR GAMING Vault White, drawn folded inwards as it rests off the head.
use super::*;

pub(super) fn angle(t: f32) -> (f32, f32, f32) {
    // See the side plate and boom in profile, then travel across the pads.
    let side = smooth(t / 1.52);
    let front = smooth((t - 1.52) / 2.25);
    let settle = smooth((t - 3.77) / 1.63);
    (
        -0.64 - 0.70 * side + 1.81 * front - 1.18 * settle,
        -0.092 + 0.093 * side - 0.046 * front - 0.052 * settle,
        0.974,
    )
}

// The website can still show the reference headset without disk access.
// Only the offline exporter builds this geometry on Windows.
#[cfg(any(test, target_arch = "wasm32"))]
type Builder = super::bake::Recorder;

// An insulated lead and a flexible microphone stem share the same sweep.
#[cfg(any(test, target_arch = "wasm32"))]
fn lead(scene: &mut Builder, [a, b, c, d]: [V; 4], radius: f32, steps: usize) {
    scene.patch(steps, 10, Finish::Porcelain, &|t, j| {
        let s = 1. - t;
        let p = a * (s * s * s) + b * (3. * t * s * s) + c * (3. * t * t * s) + d * (t * t * t);
        let dir = ((b - a) * (s * s) + (c - b) * (2. * s * t) + (d - c) * (t * t)).norm();
        let u = dir.cross(Y).norm();
        p + (u * cos(TAU * j) + dir.cross(u) * sin(TAU * j)) * radius
    })
}

#[cfg(any(test, target_arch = "wasm32"))]
impl Builder {
    fn vault_lock(&mut self, p: V, w: V, h: V, axis: V) {
        // Shallow chamfer around a squared injection-moulded cover.
        self.patch(24, 6, Finish::Porcelain, &|i, j| {
            let (z, k) = [
                (-1., 0.),
                (-1., 0.87),
                (-0.92, 1.),
                (0.83, 1.),
                (0.98, 0.91),
                (1., 0.8),
                (1., 0.),
            ][(j * 6. + 0.5) as usize];
            let flat = |n: f32| root(root(n.abs())).copysign(n);
            p + axis * z + (w * flat(cos(TAU * i)) + h * flat(sin(TAU * i))) * k
        })
    }

    pub(super) fn vault(&mut self) {
        use Finish::*;
        // Wide, flat band with a rolled seam on both edges.
        self.surface(
            56,
            20,
            Microfiber,
            &|i, j| {
                let t = (i - 0.5) * PI;
                let (z, r) = [
                    (-14., 0.),
                    (-13.9, 2.8),
                    (-12.9, 4.1),
                    (-12., 4.45),
                    (-11.4, 4.06),
                    (-10.6, 4.45),
                    (0., 4.9),
                    (10.6, 4.45),
                    (11.4, 4.06),
                    (12., 4.45),
                    (12.9, 4.1),
                    (13.9, 2.8),
                    (14., 0.),
                    (13.4, -3.6),
                    (10., -5.5),
                    (6., -5.87),
                    (0., -6.05),
                    (-6., -5.87),
                    (-10., -5.5),
                    (-13.4, -3.6),
                    (-14., 0.),
                ][(j * 20. + 0.5) as usize];
                V((54.6 + r) * sin(t), 43.8 + (44.7 + r) * cos(t), z)
            },
            &|_, j| {
                if (j - 0.20).abs() < 0.02 || (j - 0.40).abs() < 0.02 {
                    0.89
                } else {
                    1.
                }
            },
        );
        for s in [-1., 1.] {
            // n is outward from the cushion, up follows the tilt of the cup.
            let n = V(s * 0.992, -0.125, 0.).norm();
            let up = V(s * 0.125, 0.992, 0.).norm();
            let p = V(s * 32.4, -29., 0.);
            let lock = V(s * 54.6, 34., 0.);
            self.vault_lock(lock, X * 6.65, Z * 16.8, Y * 11.3);
            self.pipe(lock - Y * 10., lock - Y * 16., 5.2, Satin);
            for sign in [-1., 1.] {
                let screw = lock - X * (s * 6.7) + Z * (sign * 9.8);
                self.oval(screw, X * 0.55, Y * 1.76, Z * 1.76, Engraved);
                self.oval(screw - X * (s * 0.35), X * 0.55, Y * 1.05, Z * 1.05, Port);
            }
            lead(
                self,
                [
                    lock - Z * 15.7,
                    lock - Z * 34. - Y * 1.2,
                    lock - Z * 47. - Y * 16.,
                    p + n * 5. + up * 36. - Z * 18.,
                ],
                0.93,
                18,
            );

            // The cup is a rounded rectangle with a recessed lid and a narrow reveal.
            self.shells(
                p,
                Z,
                up,
                n,
                &[
                    (-6., 32., 39.),
                    (-5.3, 34.2, 41.1),
                    (-3.5, 34.8, 42.),
                    (-1.5, 34.6, 41.7),
                    (-1., 33.8, 41.1),
                    (0., 34.4, 41.6),
                    (7., 34.2, 41.4),
                    (11., 33.45, 40.8),
                    (14.7, 31.8, 39.),
                    (17., 29.1, 36.4),
                    (17.5, 26.2, 33.8),
                    (17.1, 24.6, 32.15),
                ],
                White,
                true,
            );
            self.shells(
                p,
                Z,
                up,
                n,
                &[(16.7, 26.8, 34.), (17.38, 25.55, 32.8), (17.2, 23.5, 30.5)],
                Tint(0xa4a4a4),
                true,
            );
            self.shells(
                p,
                Z,
                up,
                n,
                &[
                    (17.25, 25.15, 32.45),
                    (17.95, 24.65, 31.95),
                    (18.37, 22.4, 29.5),
                    (18.75, 0.05, 0.05),
                ],
                Porcelain,
                true,
            );
            self.vault_mark(p + n * 18.9, n, up);

            // Double welt, deep pad and the smaller textile well inside.
            self.shells(
                p,
                Z,
                up,
                n,
                &[
                    (-4.8, 32.8, 40.2),
                    (-5.9, 34.7, 41.9),
                    (-7., 34.2, 41.5),
                    (-8., 34.7, 42.1),
                    (-10.2, 35.45, 42.5),
                    (-18., 35.45, 42.65),
                    (-23., 35., 42.),
                    (-26.1, 33.55, 40.35),
                    (-28., 30.5, 37.5),
                    (-28.6, 23.1, 32.),
                    (-28., 18.4, 26.2),
                    (-27.2, 16.3, 24.4),
                    (-26.4, 16., 24.1),
                    (-25.8, 16.4, 24.5),
                    (-24.9, 15.2, 23.4),
                    (-20., 14.55, 22.9),
                    (-9., 15.1, 23.6),
                    (-5., 17.2, 25.3),
                ],
                Earpad,
                true,
            );
            self.shells(
                p,
                Z,
                up,
                n,
                &[(-6., 18.5, 26.), (-5.7, 14.9, 22.9), (-3., 0.05, 0.05)],
                Lining,
                true,
            );

            // Thin stamped fork. The arch is open above the cup, with pivots at its equator.
            self.patch(36, 8, Tint(0xc2c2c4), &|i, j| {
                let a = (i - 0.5) * PI;
                let (z, edge) = [
                    (-1., -0.85),
                    (-0.73, -1.),
                    (0.73, -1.),
                    (1., -0.85),
                    (1., 0.85),
                    (0.73, 1.),
                    (-0.73, 1.),
                    (-1., 0.85),
                    (-1., -0.85),
                ][(j * 8. + 0.5) as usize];
                let height = rounded(cos(a));
                p + n * (4.8 + z + 10.4 * height)
                    + Z * ((37.6 + edge * 1.55) * rounded(sin(a)))
                    + up * (2. + (49.5 + edge * 5.55) * height)
            });
            for sign in [-1., 1.] {
                let pivot = p + n * 4.8 + Z * (sign * 36.5) + up * 1.7;
                self.vault_lock(pivot, Z * 3.45, up * 5.95, n * 4.3);
                self.oval(pivot + n * 4.35, n * 0.7, up * 1.8, Z * 1.8, Engraved);
                self.oval(pivot + n * 4.89, n * 0.35, up * 1.1, Z * 1.1, Port);
            }
            if s > 0. {
                self.vault_mic(p, n, up)
            }
        }
    }

    fn vault_mark(&mut self, p: V, n: V, up: V) {
        // Two angular eyebrows above the staggered double-V emblem.
        for side in [-1., 1.] {
            let draw = |scene: &mut Builder, base: V, k: f32, f: Finish| {
                let point = |d: f32, h: f32| base + Z * (k * d * side) + up * (h * k);
                for [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] in [
                    [(1.55, 1.), (3.43, 5.36), (9.55, 9.6), (6.8, 3.56)],
                    [(0., -4.47), (2.84, -1.13), (8.78, 0.99), (3.18, -8.65)],
                    [(0., -4.47), (3.18, -8.65), (0., -6.27), (0., -6.27)],
                ] {
                    scene.patch(1, 1, f, &|i, j| {
                        (point(x0, y0) * (1. - i) + point(x1, y1) * i) * (1. - j)
                            + (point(x3, y3) * (1. - i) + point(x2, y2) * i) * j
                    });
                }
            };
            draw(self, p, 1.05, Finish::Tint(0x728a80));
            draw(self, p + n * 0.14, 0.96, Finish::Enamel);
        }
    }

    fn vault_mic(&mut self, p: V, n: V, up: V) {
        use Finish::*;
        let socket = p + n * 7.6 + Z * 28. - up * 22.;
        let out = (Z * 0.77 - up * 0.64).norm();
        let end = socket + out * 15.;
        self.shells(
            socket,
            n,
            out.cross(n),
            out,
            &[
                (-1., 4.25, 4.25),
                (3.1, 4.35, 4.35),
                (3.7, 3.95, 3.95),
                (4.2, 4.27, 4.27),
                (5., 3.9, 3.9),
                (5.8, 4.14, 4.14),
                (6.4, 3.86, 3.86),
                (14., 2.8, 2.8),
                (15., 1.25, 1.25),
            ],
            Porcelain,
            false,
        );
        let tip = V(-9., -83.5, 87.);
        let axis = V(-0.75, 0.22, 0.63).norm();
        lead(
            self,
            [end, end + out * 26., tip - axis * 30., tip],
            1.38,
            24,
        );
        let across = axis.cross(Y).norm();
        self.shells(
            tip,
            across,
            across.cross(axis),
            axis,
            &[
                (-14., 0.02, 0.02),
                (-13.6, 5.2, 5.2),
                (-12., 7.5, 7.5),
                (-8.8, 8.7, 8.7),
                (-2., 9.2, 9.2),
                (5., 9.12, 9.12),
                (10.1, 8.24, 8.24),
                (13., 6.23, 6.23),
                (14., 3.45, 3.45),
                (14.4, 0.01, 0.01),
            ],
            Foam,
            false,
        );
    }
}
