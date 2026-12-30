//! Two local speaker models. The light sweep and the five segments use
//! animation time only. There is no audio capture or microphone access.
use super::*;

pub(super) fn angle(kind: Kind, t: f32) -> (f32, f32, f32) {
    let enter = smooth(t / 1.83);
    let orbit = smooth((t - 1.83) / 1.93);
    let rest = smooth((t - 3.76) / 1.63);
    if kind == Kind::Mini {
        (
            -1.19 + 1.64 * enter - 0.87 * orbit + 0.39 * rest,
            0.57 - 0.335 * enter + 0.208 * orbit - 0.151 * rest,
            1.028,
        )
    } else {
        (
            1.24 - 1.88 * enter + 1.015 * orbit - 0.535 * rest,
            0.41 - 0.18 * enter + 0.135 * orbit - 0.087 * rest,
            0.955,
        )
    }
}

fn wave(turns: f32) -> f32 {
    sin((turns - (turns as i32) as f32) * TAU)
}
#[inline(always)]
fn tent(x: f32) -> f32 {
    let p = x + 512.;
    // Local cloth coordinates stay within the cylinder/box surface.
    #[cfg(target_arch = "wasm32")]
    let whole = p as i32;
    #[cfg(target_arch = "x86_64")]
    let whole = unsafe {
        use core::arch::x86_64::*;
        _mm_cvttss_si32(_mm_set_ss(p))
    };
    1. - (2. * (p - whole as f32) - 1.).abs()
}
fn quarter(x: f32, z: f32) -> f32 {
    // Approximate absolute polar angle on the cylindrical face.
    let u = x.min(z) / x.max(z).max(0.01);
    let a = u * (PI * 0.25 + 0.273 * (1. - u));
    if x < z {
        a
    } else {
        FRAC_PI_2 - a
    }
}
struct Lights {
    mini: bool,
    pale: bool,
    energy: f32,
    beams: [f32; 5],
    phase: V,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lamp_and_display_animate_then_hold_their_last_frame() {
        for (mini, pale) in [(true, true), (true, false), (false, false), (false, true)] {
            let color = V(16., 16., 18.);
            let panel = if mini {
                V(0., -4., 85.)
            } else {
                V(0., 5., 46.)
            };
            let rim = if mini {
                V(75.5, 43., 0.)
            } else {
                V(0., 69.6, 37.6)
            };
            let start = Lights::new(mini, pale, 0.);
            let moving = Lights::new(mini, pale, 1.4);
            let end = Lights::new(mini, pale, 5.4);
            let held = Lights::new(mini, pale, 6.1);
            assert_ne!(
                start.cloth(color, panel).rgb(),
                moving.cloth(color, panel).rgb()
            );
            assert_ne!(
                start.ring(color, rim, !mini).rgb(),
                moving.ring(color, rim, !mini).rgb()
            );
            assert_ne!(moving.beams, end.beams);
            assert_eq!(held.beams, end.beams);
            assert_eq!(
                held.ring(color, rim, !mini).rgb(),
                end.ring(color, rim, !mini).rgb()
            );
            assert!(end.beams[2] > end.beams[1] && end.beams[1] > end.beams[0]);
            assert_eq!(end.beams[0], end.beams[4]);
        }
    }
}
impl Lights {
    fn new(mini: bool, pale: bool, t: f32) -> Self {
        let t = t.min(5.38);
        let enter = smooth((t - 0.14) / 0.69);
        let settle = smooth((t - 4.36) / 1.);
        let blink = enter * (1. - settle);
        let mut beams = [0.; 5];
        for (i, b) in beams.iter_mut().enumerate() {
            let k = i as f32;
            let shape = [0.33, 0.65, 1., 0.65, 0.33][i];
            let osc = wave(t * 0.84 - 0.19 * k) + 0.54 * wave(t * 1.36 + k * 0.13);
            let h = unit(shape * (1. - 0.14 * blink) + blink * (0.075 + 0.246 * osc));
            *b = (0.26 + 0.74 * h) * smooth((t - 0.19 - 0.05 * k) / 0.38);
        }
        Self {
            mini,
            pale,
            beams,
            energy: enter * (1. + 0.12 * wave(t * 0.8) * blink),
            phase: V(wave(0.04 + t * 0.63), 0., wave(0.29 + t * 0.63)),
        }
    }
    fn cloth(&self, base: V, p: V) -> V {
        let x = p.0;
        let y = p.1;
        let z = p.2;
        let u = if self.mini {
            let a = quarter(x.abs(), z.abs());
            (if z < 0. { PI - a } else { a }).copysign(x) * 85.
        } else if x.abs() > z.abs() {
            (92. - z).copysign(x)
        } else {
            x
        };
        let (pitch, radius, peak, cy) = if self.mini {
            (18.55, 5.24, 24., -5.4)
        } else {
            (10.65, 2.69, 15.5, 6.5)
        };
        // Crossed threads in local coordinates, so the fabric and LEDs
        // follow the speaker even at glancing angles.
        let (a, b) = if self.mini {
            (u * 0.422, y * 0.322)
        } else {
            (u * 0.469, y * 0.355)
        };
        let interlock = tent(a + b) * tent(a - b);
        let fiber = if self.pale {
            12.4 - 51. * interlock
        } else {
            6.5 - 28. * interlock
        };
        let mut c = base + V(1., 1., 1.05) * fiber;
        if z < 0. || u.abs() > 2.87 * pitch || (y - cy).abs() > peak + 9. {
            return c;
        }
        let idx = ((u / pitch + 2.5) as usize).min(4);
        let h = self.beams[idx] * peak;
        if h < 0.1 {
            return c;
        }
        let dx = u - (idx as f32 - 2.) * pitch;
        let dy = ((y - cy).abs() - (h - radius).max(0.)).max(0.);
        let d = root(dx * dx + dy * dy) - radius.min(h);
        let fill = unit(0.54 - 1.63 * d) * self.energy.min(1.);
        let light = if self.pale {
            V(60., 14., 183.) + V(32., 23., 56.) * unit(0.43 + 0.022 * (y - cy))
        } else {
            let halo = sq(unit(1. - d.max(0.) / 5.5));
            c = c + V(59., 56., 69.) * (halo * self.energy);
            V(255., 254., 255.)
        };
        c * (1. - fill) + light * fill
    }
    fn ring(&self, base: V, p: V, band: bool) -> V {
        let distance = root(p.0 * p.0 + p.2 * p.2);
        let phase = unit(0.5 + 0.5 * p.dot(self.phase) / distance.max(1.));
        let hot = sq(sq(sq(phase)));
        let violet = V(84., 26., 239.) + V(80., 21., 16.) * phase;
        if self.mini {
            let d = (distance - 75.5).abs();
            let c = if self.pale {
                V(232., 233., 241.) + V(13., 13., 13.) * unit(-p.0 * 0.01)
            } else {
                base
            };
            let glow = 0.335 * sq(unit(1. - d * 0.085));
            let alpha = (glow + (1. - glow) * unit((2.55 - d) * 2.55)) * self.energy.min(1.);
            c * (1. - alpha) + (violet + V(36., 88., 20.) * hot) * alpha
        } else if band {
            let edge = unit((p.1 - 68.5) * 1.52) * unit((71.11 - p.1) * 1.58);
            let beam = if self.pale {
                violet + V(36., 88., 20.) * hot
            } else {
                V(169., 107., 255.) + V(52., 74., 26.) * phase + V(102., 114., 92.) * hot
            };
            base + beam * (self.energy * (0.58 + 0.42 * edge))
        } else {
            let halo = sq(unit(1. - (distance - 37.6).abs() / 7.8));
            if self.pale {
                let top = V(206., 208., 215.) + base * 0.62;
                let alpha = self.energy * halo * (0.21 + 0.34 * hot);
                return top * (1. - alpha) + violet * alpha;
            }
            base + violet * (self.energy * halo * (0.38 + 0.51 * hot))
        }
    }
}
impl Scene {
    pub(super) fn station_lighting(&mut self, kind: Kind, appearance: Appearance, t: f32) {
        let mini = kind == Kind::Mini;
        let color = match appearance {
            Appearance::Station(c) => c,
            _ => kind.station_default().unwrap_or(StationColor::Navy),
        };
        let pale = color == StationColor::White;
        let light = Lights::new(mini, pale, t);
        let inv = 1. / (self.scale * 1290.);
        for (j, row) in self.depth.chunks_mut(self.size).enumerate() {
            let y = self.oy - (j as i32 as f32 + 0.5);
            for (i, pixel) in row.iter_mut().enumerate() {
                let pass = pixel.color >> 24;
                if pass == 0 {
                    continue;
                }
                // Inverse projection uses the nearest surface in the depth buffer.
                let k = (1290. - pixel.depth) * inv;
                let x = (i as i32 as f32 + 0.5 - self.ox) * k;
                let z = self.u * pixel.depth - self.v * y * k;
                let local = V(
                    self.a * x - self.b * z,
                    self.u * y * k + self.v * pixel.depth,
                    self.b * x + self.a * z,
                );
                let c = pixel.color;
                let base = V(
                    ((c >> 16) & 255) as f32,
                    ((c >> 8) & 255) as f32,
                    (c & 255) as f32,
                );
                pixel.color = if pass == 1 {
                    light.cloth(base, local)
                } else {
                    light.ring(base, local, pass == 3)
                }
                .rgb();
            }
        }
    }
}
#[cfg(any(test, target_arch = "wasm32"))]
impl super::bake::Recorder {
    pub(super) fn station(&mut self, kind: Kind, appearance: Appearance) {
        let mini = kind == Kind::Mini;
        let color = match appearance {
            Appearance::Station(c) => c,
            _ => kind.station_default().unwrap_or(StationColor::Navy),
        };
        let pale = color == StationColor::White;
        let cloth = if pale {
            Finish::Cloth
        } else {
            Finish::Dyed(color)
        };
        if mini {
            self.mini(cloth, pale)
        } else {
            self.tower(cloth, pale)
        }
    }
    fn mini(&mut self, cloth: Finish, pale: bool) {
        use Finish::*;
        let rim = if pale { White } else { Dial };
        self.shells(
            V::default(),
            X,
            Z,
            Y,
            &[
                (-44., 0.05, 0.05),
                (-44., 79., 79.),
                (-43.55, 81.86, 81.86),
                (-42.6, 83.45, 83.45),
                (-40.55, 84.66, 84.66),
                (-38., 85., 85.),
                (37.25, 85., 85.),
                (39.8, 84.68, 84.68),
                (41., 83.96, 83.96),
                (41.86, 82.6, 82.6),
            ],
            cloth,
            false,
        );
        self.shells(
            V::default(),
            X,
            Z,
            Y,
            &[
                (40.7, 84., 84.),
                (41.85, 83.7, 83.7),
                (42.74, 82.7, 82.7),
                (43.2, 81.5, 81.5),
                (43.24, 79.55, 79.55),
            ],
            rim,
            false,
        );
        self.shells(
            V::default(),
            X,
            Z,
            Y,
            &[(43.25, 79.65, 79.65), (43.2, 0.05, 0.05)],
            Halo,
            false,
        );
        for s in [-1., 1.] {
            let key = X * (s * 39.) + Y * 44.;
            self.pipe(
                key - X * 7.44 - Y * 0.43 + Z * 0.41,
                key + X * 7.44 - Y * 0.43 + Z * 0.41,
                1.6,
                Engraved,
            );
            self.pipe(key - X * 7.44, key + X * 7.44, 1.46, White);
            for d in [-1., 1.] {
                self.oval(key + X * (d * 7.44), X * 1.4, Y * 1.4, Z * 1.4, White);
                let hole = X * (s * 33.) + Z * (d * 43.44) + Y * 43.23;
                self.oval(hole, X * 1.06, Y * 0.23, Z * 1.06, Engraved);
            }
            if s > 0. {
                self.pipe(
                    key - Z * 7.62 - Y * 0.41,
                    key + Z * 7.62 - Y * 0.41,
                    1.58,
                    Engraved,
                );
                self.pipe(key - Z * 7.62, key + Z * 7.62, 1.45, White)
            }
        }
        // Folded identification tab and raised Я on the front-right edge.
        let outward = V(0.51, 0., 0.86).norm();
        let right = V(outward.2, 0., -outward.0);
        let p = outward * 85.25 + Y * 25.8;
        self.shells(
            p,
            right,
            outward,
            Y,
            &[
                (-7.7, 0.05, 0.05),
                (-7.28, 2.61, 0.74),
                (-6.29, 4.56, 0.89),
                (-4.28, 6.35, 0.96),
                (-2., 7.38, 1.),
                (1., 7.6, 1.01),
                (14.45, 7.6, 1.03),
            ],
            if pale { Porcelain } else { Dial },
            true,
        );
        self.patch(16, 14, rim, &|i, j| {
            let theta = FRAC_PI_2 * i;
            let r = 4.49 + 1.12 * sin(j * TAU);
            p + Y * 14.3 - outward * 4.5
                + (outward * cos(theta) + Y * sin(theta)) * r
                + right * (7.63 * rounded(cos(j * TAU)))
        });
        for (lift, finish) in [(0., Engraved), (0.68, White)] {
            let badge = p + outward * (1.65 + lift) + Y * (4. + lift);
            let size = 0.84;
            self.pipe(
                badge + right * 2.7 - Y * 4.9,
                badge + right * 2.7 + Y * 4.9,
                size,
                finish,
            );
            self.pipe(badge + right * 2.7 + Y * 4.5, badge + Y * 4.5, size, finish);
            self.pipe(
                badge - right * 0.31 - Y * 0.7,
                badge + right * 2.6 - Y * 0.7,
                size,
                finish,
            );
            self.pipe(
                badge - right * 2.9 - Y * 4.8,
                badge + right * 0.2 - Y * 0.43,
                size,
                finish,
            );
            self.patch(12, 8, finish, &|i, j| {
                let a = PI * i;
                badge
                    + Y * 1.93
                    + (Y * cos(a) - right * sin(a)) * (2.61 + size * cos(j * TAU))
                    + outward * (size * sin(j * TAU))
            })
        }
    }
    // Round corners are true quarter circles with flats between them.
    pub(super) fn box_rings(&mut self, profile: &[(f32, f32, f32)], finish: Finish) {
        let n = profile.len() - 1;
        self.patch(128, n, finish, &|i, j| {
            let (height, half, r) = profile[(j * n as f32 + 0.5) as usize];
            let s = 4. * i;
            let k = s as usize;
            let u = s - k as f32;
            let edge = half - r;
            let (x, z) = if u < 0.75 {
                (edge * (u * 2. / 0.75 - 1.), half)
            } else {
                let a = (u - 0.75) * TAU;
                (edge + r * sin(a), edge + r * cos(a))
            };
            match k % 4 {
                0 => V(x, height, z),
                1 => V(z, height, -x),
                2 => V(-x, height, -z),
                _ => V(-z, height, x),
            }
        })
    }
    fn tower(&mut self, cloth: Finish, pale: bool) {
        use Finish::*;
        let dial = if pale { Porcelain } else { Dial };
        let glyph = if pale { Port } else { White };
        self.box_rings(
            &[
                (-74.88, 0.02, 0.01),
                (-74.85, 42.56, 6.),
                (-74.4, 44.03, 7.1),
                (-73.5, 45.45, 7.36),
                (-71.3, 46., 7.64),
                (64.55, 46., 7.64),
                (66., 45.67, 7.46),
                (67.18, 44.77, 7.35),
                (67.65, 43.68, 7.26),
            ],
            cloth,
        );
        self.box_rings(
            &[
                (66.99, 44.16, 7.3),
                (67.93, 44.25, 7.14),
                (68.42, 43.62, 7.03),
            ],
            dial,
        );
        self.box_rings(
            &[(68.42, 43.68, 7.03), (68.4, 31., 5.), (68.4, 0.04, 0.02)],
            Halo,
        );
        self.shells(
            V::default(),
            X,
            Z,
            Y,
            &[
                (68.46, 37.12, 37.12),
                (68.74, 37.7, 37.7),
                (70.81, 37.7, 37.7),
                (71., 36.5, 36.5),
            ],
            Ring,
            false,
        );
        self.shells(
            V::default(),
            X,
            Z,
            Y,
            &[
                (70.81, 36.9, 36.9),
                (71., 37.21, 37.21),
                (76.56, 37.21, 37.21),
                (77.05, 37.02, 37.02),
                (77.24, 36.59, 36.59),
                (77.35, 29., 29.),
                (77.35, 0.08, 0.08),
            ],
            dial,
            false,
        );
        for s in [-1., 1.] {
            let p = X * (s * 21.52) + Y * 77.34;
            self.shells(
                p,
                X,
                Z,
                Y,
                &[
                    (0., 5.6, 5.6),
                    (0.48, 5.71, 5.71),
                    (0.98, 5.3, 5.3),
                    (1., 0.07, 0.07),
                ],
                if pale { Satin } else { Hole },
                false,
            );
            let p = p + Y * 1.18;
            if s > 0. {
                self.patch(1, 1, glyph, &|u, v| {
                    p - X * 3.54 + X * (3.5 * u) + Z * ((1. - u) * (v - 0.5) * 4.46)
                });
                for q in [1.37, 3.15] {
                    self.pipe(p + X * q + Z * 2.03, p + X * q - Z * 2.03, 0.56, glyph)
                }
            } else {
                self.pipe(
                    p - X * 2.77 + Z * 2.51,
                    p + X * 2.77 - Z * 2.51,
                    0.52,
                    glyph,
                );
                self.patch(16, 6, glyph, &|u, v| {
                    let a = u * TAU;
                    p + (X * cos(a) + Z * sin(a)) * (2. + 0.48 * sin(v * TAU))
                        + Y * (0.48 * cos(v * TAU))
                });
                // The glyph stem ends 1.14 units above the ring, not at an angle.
                const STEM_TIP: f32 = (2.0_f64 + 1.14) as f32;
                self.pipe(p + Z * 2., p + Z * STEM_TIP, 0.42, glyph)
            }
        }
    }
}
