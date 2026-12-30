//! Desktop FIFINE with a separate pop screen and rear pivoting stand.
//! The illumination is a function of the card clock. No microphone input.
use super::*;
#[cfg(any(test, target_arch = "wasm32"))]
use crate::models::FifineColor;

pub(super) fn angle(t: f32) -> (f32, f32, f32) {
    let sweep = smooth((t - 0.22) / 2.8) - smooth((t - 3.02) / 2.38);
    (-0.88 + 1.78 * sweep, 0.112 + 0.052 * sweep, 1.035)
}

pub(super) fn blend(face: u32, through: u32, amount: u32) -> u32 {
    let a = amount.min(256);
    let mix = |mask| (((face & mask) * (256 - a) + (through & mask) * a) >> 8) & mask;
    mix(0xff00ff) | mix(0xff00)
}

#[cfg(any(test, target_arch = "wasm32"))]
fn radial(a: f32) -> V {
    X * sin(a) + Z * cos(a)
}

#[cfg(any(test, target_arch = "wasm32"))]
impl super::bake::Recorder {
    pub(super) fn fifine(&mut self, color: FifineColor, t: f32) {
        use Finish::*;
        let white = color == FifineColor::White;
        let metal = if white { White } else { Anodized };
        let trim = if white { Satin } else { Tint(0x17161a) };
        let bevel = if white { Engraved } else { Tint(0x46444b) };
        let screen = Tint(0x19181e);
        let ring = |s: &mut super::bake::Recorder, mat: Finish, profile: &[(f32, f32)]| {
            let m = profile.len() - 1;
            s.patch(48, m, mat, &|i, j| {
                let (y, r) = profile[(j * m as f32 + 0.5) as usize];
                Y * y + radial(i * TAU - PI) * r
            });
        };

        // Weighted disc with a thin base rim and a folded support at the rear.
        ring(
            self,
            trim,
            &[(-86.7, 0.01), (-86.7, 35.9), (-86.3, 37.25), (-85.4, 37.3)],
        );
        ring(
            self,
            metal,
            &[
                (-85.6, 37.1),
                (-85.4, 37.75),
                (-84.8, 38.),
                (-80.1, 38.),
                (-79.35, 37.6),
                (-79.05, 36.74),
                (-79., 33.),
                (-79., 0.01),
            ],
        );
        self.patch(14, 6, metal, &|i, j| {
            let (y, z) = [
                (-82., -28.),
                (-82., -33.),
                (-80., -36.),
                (-77., -39.),
                (-72., -40.),
                (-7., -40.),
                (-5., -40.),
            ][(j * 6. + 0.5) as usize];
            let (x, dz) = [
                (-8.8, -2.4),
                (-8.8, 3.4),
                (-8., 4.2),
                (-6.55, 4.2),
                (-6.2, 3.9),
                (-6.2, 0.4),
                (-5.5, -0.35),
                (5.5, -0.35),
                (6.2, 0.4),
                (6.2, 3.9),
                (6.55, 4.2),
                (8., 4.2),
                (8.8, 3.4),
                (8.8, -2.4),
                (-8.8, -2.4),
            ][(i * 14. + 0.5) as usize];
            V(x, y, z + dz)
        });
        let axis = V(0., -5.6, -40.);
        self.shells(
            axis,
            Y,
            Z,
            X,
            &[
                (-10., 0.01, 0.01),
                (-10., 6., 6.),
                (-8., 7., 7.),
                (10., 7., 7.),
                (11.2, 6.5, 6.5),
                (11.2, 0.01, 0.01),
            ],
            metal,
            false,
        );
        self.pipe(axis + X * 10., axis + X * 16., 4.8, trim);
        self.shells(
            axis + X * 16.85,
            (Y - Z) * 0.707,
            (Y + Z) * 0.707,
            X,
            &[
                (-2., 0.01, 0.01),
                (-1.7, 5.65, 8.28),
                (-0.9, 6.1, 8.97),
                (3.1, 6.1, 8.97),
                (3.68, 5.8, 8.36),
                (3.68, 0.01, 0.01),
            ],
            metal,
            true,
        );

        // Condenser body, a suspended collar and the recessed touch surface.
        ring(
            self,
            metal,
            &[
                (-34., 0.01),
                (-34., 19.7),
                (-33.8, 21.),
                (-33., 21.8),
                (13., 21.8),
                (16., 22.1),
                (17.6, 21.7),
                (17.85, 20.9),
            ],
        );
        ring(self, trim, &[(-34.4, 0.01), (-34.4, 17.65), (-34., 19.1)]);
        ring(
            self,
            metal,
            &[
                (-16.4, 34.4),
                (-16.4, 37.4),
                (-15.9, 38.3),
                (-15.2, 38.43),
                (3.4, 38.43),
                (4., 38.1),
                (4.25, 37.45),
                (4.25, 34.1),
                (3.8, 33.6),
                (-15.9, 33.6),
                (-16.4, 34.4),
            ],
        );
        for k in [0., PI * 0.5, PI, -PI * 0.5] {
            let r = radial(k);
            self.pipe(r * 20. - Y * 6., r * 35. - Y * 6., 1.64, trim);
        }
        ring(
            self,
            trim,
            &[(3.8, 20.), (3.8, 22.4), (5.1, 22.4), (5.45, 21.65)],
        );
        ring(
            self,
            metal,
            &[
                (78.3, 20.),
                (78.4, 21.5),
                (79.1, 22.1),
                (82.5, 22.1),
                (83.3, 21.76),
                (84., 20.65),
                (84., 0.01),
            ],
        );
        ring(
            self,
            trim,
            &[
                (84., 19.65),
                (84.35, 20.),
                (84.9, 19.9),
                (85.2, 18.8),
                (85.2, 0.01),
            ],
        );
        // Mesh lights stay attached to the cylinder even when the card is held.
        let phase = backlight(t, white);
        self.patch(50, 16, Backlight(phase), &|i, j| {
            radial(i * TAU - PI) * 21.33 + Y * (16.9 + 62.2 * j)
        });
        for a in [-FRAC_PI_2, FRAC_PI_2] {
            self.patch(6, 16, metal, &|i, j| {
                let corners = sq(unit((j - 0.5).abs() * 8. - 3.));
                let x = 2. * i - 1.;
                radial(a + x * (0.12 + 0.27 * corners)) * (22.12 - 0.43 * sq(sq(x)))
                    + Y * (15.8 + 64. * j)
            });
        }

        // Projecting band carrying the two standoffs and the front wordmark.
        let lip =
            |s: &mut super::bake::Recorder, profile: &[(f32, f32)], angle: f32, mat: Finish| {
                let m = profile.len() - 1;
                s.patch(28, m, mat, &|i, j| {
                    let (y, r) = profile[(j * m as f32 + 0.5) as usize];
                    radial((2. * i - 1.) * angle) * r + Y * y
                })
            };
        lip(
            self,
            &[
                (-17.2, 37.3),
                (-17.2, 39.1),
                (-16.8, 39.5),
                (4.2, 39.5),
                (4.65, 39.),
                (4.65, 32.),
                (4.3, 31.5),
                (2., 31.5),
            ],
            0.65,
            metal,
        );
        self.fifine_name(if white { Engraved } else { Hole });
        for sign in [-1., 1.] {
            let post = radial(0.354 * sign) * 36.5;
            self.pipe(post + Y * 4., post + Y * 11.7, 2.25, metal);
            self.pipe(post + Y * 10., post + Y * 13., 1.58, bevel);
        }
        lip(
            self,
            &[
                (11.3, 34.1),
                (11.3, 37.),
                (11.6, 37.4),
                (16.15, 37.4),
                (16.4, 37.),
                (16., 35.),
            ],
            0.644,
            screen,
        );
        // This is the last surface. Holes reveal the already shaded body behind it.
        self.patch(32, 22, Filter, &|i, j| {
            let x = 2. * i - 1.;
            let trim = unit((x.abs() - 0.79) * 4.76);
            radial(x * 0.641) * 37.1 + Y * (15.7 + (65.1 - 6.1 * (1. - root(1. - sq(trim)))) * j)
        });
    }

    fn fifine_name(&mut self, ink: Finish) {
        // A few strokes follow the curvature of the mounting band.
        let mut stroke = |x: f32, y: f32, w: f32, h: f32| {
            self.patch(2, 1, ink, &|i, j| {
                radial((x + i * w - 7.26) / 39.6) * 39.66 + Y * (y + j * h - 8.7)
            });
        };
        for x in [0., 4.] {
            stroke(x, 0., 0.36, 4.53);
            stroke(x - 0.35, 2.83, 1.82, 0.32);
            stroke(x, 4.41, 1.4, 0.34);
            stroke(x + 2.25, 0., 0.36, 3.11);
            stroke(x + 2.25, 4.25, 0.36, 0.43);
        }
        for x in [7.7, 10.1, 11.56] {
            stroke(x, 0., 0.37, 3.05);
        }
        stroke(7.81, 2.86, 2.56, 0.35);
        for y in [0., 1.51, 2.86] {
            stroke(11.6, y, 2.76, 0.34);
        }
        stroke(14.02, 1.51, 0.34, 1.55);
    }
}

pub(super) fn backlight(t: f32, white: bool) -> f32 {
    0.11 * sin((t % 6.) * (TAU / 6.)) - if white { 0.12 } else { 0. }
}
