//! Generic silhouettes for groups of Beats products. Never show an
//! AirPods charging case for a different brand, or infer its actual paint.
use super::*;
impl Scene {
    fn cord(&mut self, path: &dyn Fn(f32) -> V, radius: f32, taper: f32) {
        self.patch(36, 10, Finish::Dark, &|u, v| {
            let tangent = (path(u + 0.002) - path(u - 0.002)).norm();
            let side = tangent.cross(Z).norm();
            let r = radius * (1. - taper * u);
            path(u) + (side * cos(TAU * v) + tangent.cross(side) * sin(TAU * v)) * r
        });
    }
    pub(super) fn beats(&mut self, style: BeatsStyle) {
        use BeatsStyle::*;
        use Finish::*;
        if style == Headband {
            return self.headset(false);
        }
        self.paint = Swatch::from(Appearance::SpaceGray);
        let wire = matches!(style, Wire | Sport);
        let hooks = matches!(style, Hook | Sport);
        let height = if wire {
            16.
        } else if hooks {
            -13.
        } else {
            -2.
        };
        let offset = if hooks { 34. } else { 43. };
        let radius = if hooks {
            16.
        } else if wire {
            14.
        } else {
            22.
        };
        let tip = |s: f32| X * (s * offset) + Y * height;
        if wire {
            self.cord(
                &|t| {
                    let a = (t - 0.5) * PI;
                    V(offset * sin(a), height - 75. * cos(a), -12. * cos(a))
                },
                1.72,
                0.,
            );
        }
        for s in [-1., 1.] {
            let p = tip(s);
            let normal = V(0.47 * s, 0.25, 0.89).norm();
            let right = Y.cross(normal).norm();
            let up = normal.cross(right);
            let out = right * s;
            let r = radius;
            if hooks {
                let arc = |t: f32| {
                    let a = 3.89 * t;
                    p + V(
                        s * (10. + 22. * (1. - cos(a))),
                        5. + 38. * sin(a),
                        -6. - 5. * t,
                    )
                };
                self.cord(&arc, 5.1, 0.45);
                self.oval(arc(1.), X * 2.8, Y * 2.8, Z * 2.8, Dark);
            } else if style == Wing {
                self.cord(
                    &|t| {
                        p + out * (13. + 22. * t - 13. * t * t) + up * (7. + 33. * t) - normal * 6.
                    },
                    9.1,
                    0.92,
                );
            }
            self.oval(
                p - normal * (0.60 * r),
                right * r,
                up * (r * 1.06),
                normal * (r * 0.95),
                Dark,
            );
            let axis = (normal + out * 0.65 + up * 0.56).norm();
            let side = Y.cross(axis).norm();
            let bud = p - axis * (r + 2.);
            self.shells(
                bud,
                side,
                axis.cross(side),
                axis,
                &[
                    (-12., 0.12, 0.12),
                    (-12., 6.5, 6.5),
                    (-11., 9.8, 9.8),
                    (-7., 12.6, 12.6),
                    (-3., 12.9, 12.9),
                    (-1., 10.1, 10.1),
                    (0., 7., 7.),
                    (11., 7., 7.),
                ],
                Port,
                false,
            );
            self.shells(
                p,
                right,
                up,
                normal,
                &[
                    (-4., r, r),
                    (2., r, r),
                    (6., r * 0.95, r * 0.95),
                    (8., r * 0.84, r * 0.84),
                    (8.1, 0.1, 0.1),
                ],
                Dial,
                false,
            );
            let b = p + normal * 8.3 - up * (r * 0.08);
            self.patch(22, 6, Satin, &|u, v| {
                let edge = 0.267 * r + 0.067 * r * cos(TAU * v);
                b + (right * cos(TAU * u) + up * sin(TAU * u)) * edge
                    + normal * (0.067 * r * sin(TAU * v))
            });
            let left = b - right * (0.267 * r);
            self.pipe(left, left + up * (0.61 * r), 0.067 * r, Satin);
        }
    }
}
