//! Max turntable. Materials are picked from the confirmed public finish code.
use super::*;
// The profile views in the reference are three seconds apart. Keep
// reducing to a single turn when interaction extends the life of a card.
pub(super) fn yaw(seconds: f32) -> f32 {
    let turns = (seconds + 0.05) / 6.;
    (turns - turns as u32 as f32) * TAU
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steady_revolution_is_continuous_across_held_cards() {
        let mut previous = yaw(0.);
        for frame in 1..=1440 {
            let a = yaw(frame as f32 / 60.);
            assert!((0.0..TAU).contains(&a));
            let delta = if a < previous {
                a + TAU - previous
            } else {
                a - previous
            };
            assert!((delta - TAU / 360.).abs() < 0.00001);
            previous = a;
        }
        assert!((yaw(1.45) - FRAC_PI_2).abs() < 0.00001);
        assert!((yaw(4.45) - 3. * FRAC_PI_2).abs() < 0.00001);
    }
}
impl Scene {
    pub(super) fn max_material(&mut self, appearance: Appearance) {
        // Identical neutral studio light in both themes. The headband
        // stays legible against charcoal without outlining the model.
        self.paint = if appearance == Appearance::SpaceGray {
            Swatch {
                cup: V(73.5, 73.5, 73.5),
                frame: V(63., 63., 63.),
                foam: V(53., 53., 53.),
            }
        } else {
            Swatch::from(appearance)
        };
        // The product shot uses a longer lens and a level axis. Keep the
        // face centred throughout the revolution, including both profiles.
        self.lens = 2000.;
    }
}
#[cfg(any(test, target_arch = "wasm32"))]
impl super::bake::Recorder {
    pub(super) fn max(&mut self) {
        use Finish::*;
        let arch = |t: f32| V(74.6 * sin(t), 5.99 + 79.35 * cos(t), 0.);
        let normal = |t: f32| V(sin(t), cos(t), 0.);
        let (cover, fabric, shell, center) = (Dark, Pad, Metal, Canopy);
        // The opening terminates in a U above each telescoping pivot.
        // The rails stay parallel over most of the crown.
        for edge in [-1., 1.] {
            self.patch(54, 14, cover, &|i, j| {
                let t = (2. * i - 1.) * 0.809;
                arch(t) + Z * (edge * 16.85 + 3.1 * cos(TAU * j)) + normal(t) * (3.1 * sin(TAU * j))
            });
        }
        self.patch(62, 22, center, &|i, j| {
            let k = 2. * j - 1.;
            let t = (i * 2. - 1.) * (0.809 + 0.216 * root(1. - k * k));
            let sag = (1. - k * k) * (7.2 + 7.15 * sq(cos(t))) * smooth((1.064 - t.abs()) / 0.352);
            arch(t) + Z * (16.85 * k) - normal(t) * sag
        });
        for s in [-1., 1.] {
            self.patch(34, 14, cover, &|i, j| {
                let a = (i - 0.5) * PI;
                let t = s * (0.809 + 0.216 * cos(a));
                let frame = V(s * cos(t), -s * sin(t), 0.) * cos(a) + Z * sin(a);
                arch(t)
                    + Z * (16.85 * sin(a))
                    + normal(t) * (3.12 * cos(j * TAU))
                    + frame * (3.12 * sin(j * TAU))
            });
            self.patch(20, 20, cover, &|i, j| {
                let t = 1.006 + 0.517 * j;
                let spread = 6.6 * sq(unit(1. - j * 4.35));
                let r = 3.08 + 1.61 * smooth(j * 6.5);
                arch(s * t) + normal(s * t) * (r * cos(i * TAU)) + Z * ((r + spread) * sin(i * TAU))
            });
            let base = arch(1.523 * s);
            self.pipe(base + Y * 0.18, base - Y * 2.72, 4.8, Pivot);
            self.pipe(base - Y * 2.72, base - Y * 2.92, 4.73, Edge);
            // The hinge sits on the outer edge, above the rolled aluminium shell.
            let n = V(s * 0.878, -0.478, 0.).norm();
            let h = V(s * 0.478, 0.878, 0.).norm();
            let z = Z;
            let p = V(s * 46.52, -43.26, 0.);
            let joint = p + h * 47.1 + n * 6.2;
            self.pipe(base - Y * 2.35, joint, 2.35, Pivot);
            self.oval(joint, X * 2.35, Y * 2.35, Z * 2.35, Pivot);
            self.oval(joint - h * 0.48, n * 3.7, h * 1.92, z * 3.8, Edge);
            self.shells(
                p,
                z,
                h,
                n,
                &[
                    (-3.55, 35.5, 43.1),
                    (-3.11, 36.48, 44.29),
                    (-1.25, 37.58, 45.77),
                    (1.8, 38.05, 46.83),
                    (4.10, 38.24, 47.30),
                    (6.85, 38.16, 47.25),
                    (9.35, 37.24, 46.30),
                    (11.45, 35.66, 44.90),
                    (13.32, 33.32, 42.55),
                    (14.78, 30.4, 39.30),
                    (15.90, 26.55, 34.48),
                    (16.67, 21.20, 27.84),
                    (17.09, 14.40, 19.24),
                    (17.24, 7.30, 9.62),
                    (17.27, 0.01, 0.01),
                ],
                shell,
                true,
            );
            self.shells(
                p,
                z,
                h,
                n,
                &[
                    (-4.21, 34.89, 42.86),
                    (-3.74, 35.38, 43.14),
                    (-3.39, 35.71, 43.26),
                    (-3.15, 35.63, 43.29),
                ],
                Edge,
                true,
            );
            self.shells(
                p,
                z,
                h,
                n,
                &[(-4.32, 34.7, 42.52), (-4.07, 22., 28.), (-4., 0.03, 0.03)],
                Mesh,
                true,
            );
            self.shells(
                p,
                z,
                h,
                n,
                &[
                    (-4.12, 31.45, 39.54),
                    (-4.71, 33.48, 41.94),
                    (-6.8, 35.5, 43.84),
                    (-9.9, 36.85, 45.36),
                    (-12.25, 37.1, 45.65),
                    (-15.40, 36.55, 45.1),
                    (-18.75, 35.12, 43.48),
                    (-20.35, 33.43, 41.80),
                    (-21.84, 31.19, 39.87),
                    (-22.24, 28.50, 37.65),
                    (-21.82, 25.54, 35.43),
                    (-20.48, 22.40, 32.75),
                    (-18.15, 20.12, 30.91),
                    (-14.04, 18.53, 29.42),
                    (-9.81, 18.42, 29.3),
                    (-6.94, 19.3, 31.31),
                    (-4.91, 21.46, 32.86),
                    (-4.12, 23.44, 35.33),
                ],
                fabric,
                true,
            );
            // The inner optical sensor is recessed behind the cushion.
            self.oval(
                p - n * 4.42 + z * (s * 6.35) - h * 3.25,
                z * 3.72,
                h * 3.72,
                n * 0.6,
                Hole,
            );
            if s > 0. {
                let knob = p + h * 44.52 + n * 6.33 + z * 16.15;
                let axis = (h + z * 0.205).norm();
                let across = (z - h * 0.205).norm();
                self.pipe(knob - axis * 2.35, knob + axis * 1.1, 3.1, Dark);
                self.shells(
                    knob,
                    n,
                    across,
                    axis,
                    &[
                        (0.22, 4.05, 4.05),
                        (0.65, 4.82, 4.82),
                        (2.65, 4.82, 4.82),
                        (2.93, 4.58, 4.58),
                        (3., 0.01, 0.01),
                    ],
                    shell,
                    false,
                );
                self.oval(knob + axis * 3., n * 3.85, axis * 0.18, across * 3.85, Dark);
                for i in 0..22 {
                    let a = i as f32 / 22. * TAU;
                    let b = knob + (n * cos(a) + across * sin(a)) * 4.8;
                    self.pipe(b + axis * 0.74, b + axis * 2.6, 0.114, Edge);
                }
                let anchor = p + h * 44.92 + n * 5.26 - z * 17.5;
                self.oval(anchor, n * 2.6, h * 1.2, (z + h * 0.25) * 5.88, Edge);
                self.oval(
                    anchor + h * 0.57,
                    n * 2.4,
                    h * 1.3,
                    (z + h * 0.25) * 5.62,
                    Dark,
                );
            }
            // Slots are in the narrow bevel; the domed back is continuous.
            for side in [-1., 1.] {
                self.oval(
                    p + n * 0.56 + z * (side * 33.14) + h * 29.5,
                    z * 2.18 - h * (side * 3.42),
                    h * 0.56 + z * (side * 0.54),
                    n * 0.45,
                    Edge,
                );
                self.oval(
                    p + n * 1.62 + z * (side * 33.0) - h * 30.18,
                    z * 2.7 + h * (side * 4.32),
                    h * 0.45 - z * (side * 0.43),
                    n * 0.57,
                    Mesh,
                );
            }
            if s > 0. {
                self.oval(p + n * 5.75 - h * 47.18, z * 4.55, n * 1.5, h * 0.66, Hole);
            }
        }
    }
}
