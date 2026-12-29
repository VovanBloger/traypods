//! Over-ear gaming headset. The boom and double chevron are specific to Vault White.
use super::*;
impl Scene {
    pub(super) fn headset(&mut self, vault: bool) {
        use Finish::*;
        self.paint = Swatch::from(Appearance::Silver);
        let arc = |t: f32| V(62.4 * sin(t), 7.2 + 70.8 * cos(t), 0.);
        self.patch(64, 30, Microfiber, &|i, j| {
            let a = (i - 0.5) * 2.86;
            let r = 10.8 + 2. * cos(a);
            arc(a) + V(sin(a), cos(a), 0.) * (r * cos(j * TAU)) + Z * (16.1 * sin(j * TAU))
        });
        for s in [-1., 1.] {
            let top = arc(s * 1.37);
            let n = V(s * 0.985, -0.171, 0.).norm();
            let up = V(s * 0.171, 0.985, 0.).norm();
            let p = V(s * 53.2, -37., 0.);
            self.shells(
                top,
                X,
                Z,
                Y,
                &[
                    (-11.9, 0.1, 0.1),
                    (-11.8, 10.9, 15.82),
                    (-11.2, 11.84, 16.44),
                    (-10., 12.1, 16.5),
                    (3.15, 12.1, 16.5),
                    (4., 11.68, 16.25),
                    (4.4, 9.2, 14.5),
                ],
                Porcelain,
                true,
            );
            let mount = p + n * 4.4 + up * 45.6;
            self.pipe(mount - Y * 3., top - Y * 10., 6.07, Satin);
            self.oval(mount, X * 6.54, Y * 6.3, Z * 10.6, Satin);
            // Flat face inset in a circular fork and a continuous padded band.
            self.shells(
                p,
                Z,
                up,
                n,
                &[
                    (-3.25, 30.4, 38.),
                    (-1., 34.9, 42.6),
                    (3.2, 36.72, 44.3),
                    (9.3, 36.75, 44.3),
                    (13., 36.1, 43.6),
                    (16., 34.76, 42.11),
                    (18.51, 32.27, 39.6),
                    (19.37, 29.42, 36.88),
                    (19.1, 29., 36.6),
                ],
                White,
                false,
            );
            self.shells(
                p,
                Z,
                up,
                n,
                &[(18.85, 30., 37.), (19.7, 29.44, 36.78), (19.6, 28.4, 35.58)],
                Engraved,
                false,
            );
            self.shells(
                p,
                Z,
                up,
                n,
                &[
                    (19.42, 29.24, 36.54),
                    (19.99, 28.54, 36.),
                    (20.3, 26.6, 32.3),
                    (20.5, 0.03, 0.03),
                ],
                Porcelain,
                false,
            );
            self.shells(
                p,
                Z,
                up,
                n,
                &[
                    (-2., 33.9, 41.92),
                    (-3.17, 34.8, 42.47),
                    (-3.92, 33.7, 41.36),
                    (-3.92, 23.9, 33.),
                    (-2.4, 19., 27.),
                    (-1.4, 12., 17.),
                    (-1., 0.06, 0.06),
                ],
                Lining,
                false,
            );
            self.shells(
                p,
                Z,
                up,
                n,
                &[
                    (-3.65, 28., 36.2),
                    (-4.23, 33.5, 41.32),
                    (-6., 35.52, 43.68),
                    (-10., 36.7, 44.28),
                    (-15., 36.56, 44.),
                    (-21., 34.84, 42.51),
                    (-24., 31.15, 39.86),
                    (-24.55, 26.3, 34.78),
                    (-23.3, 22.44, 31.34),
                    (-19., 20.65, 29.31),
                    (-13., 19.95, 28.99),
                    (-7., 20.23, 29.2),
                    (-3.66, 23.27, 32.24),
                ],
                Earpad,
                false,
            );
            self.patch(40, 14, Satin, &|i, j| {
                let t = (i - 0.5) * 2.71;
                let ext = 3.15 + sq(unit(1. - t.abs() * 1.85)) * 3.62;
                p + n * (5.33 + 4.45 * cos(j * TAU))
                    + Z * ((37.5 + sin(j * TAU) * ext) * sin(t))
                    + up * ((45.6 + sin(j * TAU) * ext) * cos(t))
            });
            for side in [-1., 1.] {
                self.oval(
                    p + n * 5.3 + Z * (side * 36.37) + up * 9.46,
                    n * 4.56,
                    Z * 3.19,
                    up * 4.45,
                    Satin,
                );
            }
            if vault {
                let mark = p + n * 20.66;
                for side in [-1., 1.] {
                    let d = Z * side;
                    self.patch(1, 1, Indigo, &|i, j| {
                        mark + d * ((1. - j) * (1.2 + i * 2.4) + j * (9.52 + i * 5.72))
                            + up * ((1. - j) * (-1.18 + i * 6.03) + j * (3.96 + i * 10.54))
                    });
                    self.patch(1, 1, Indigo, &|i, j| {
                        mark + d * (12.65 * j) + up * ((1. - j) * (-13.28 + i * 8.2) + j * 2.9)
                    });
                }
                if s > 0. {
                    let a = p + n * 6. + Z * 31.2 - up * 20.52;
                    self.oval(a, n * 5.35, up * 5.83, Z * 6., White);
                    let boom =
                        |t: f32| a + V(-55. * t * t, -18. * t * (2. - t), 40. * t * (1.84 - t));
                    self.patch(24, 12, White, &|u, v| {
                        let d = (boom(u + 0.005) - boom(u - 0.005)).norm();
                        let b = Y.cross(d).norm();
                        boom(u) + (b * cos(v * TAU) + d.cross(b) * sin(v * TAU)) * 3.13
                    });
                    self.oval(boom(1.), X * 12.46, Y * 8.64, Z * 8.64, Satin);
                }
            }
        }
    }
}
