//! Small CPU renderer for the short product animation. Surface normals,
//! depth and lighting are recomputed as the camera moves. This path never
//! starts a graphics driver context. Native cards release the scene at rest.
use crate::devices::Kind;
use crate::models::{Appearance, BeatsStyle, StationColor};
#[cfg(any(test, target_arch = "wasm32"))]
mod bake;
#[cfg(test)]
pub(crate) use bake::fixture as test_file;
#[cfg(any(test, target_arch = "wasm32"))]
mod beats;
#[cfg(any(test, target_arch = "wasm32"))]
mod monitor;
mod pack;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use pack::Family;
pub(crate) use pack::Playback;

pub(crate) mod community;
pub(crate) mod detail;
mod earbuds;
mod fifine;
#[cfg(any(test, target_arch = "wasm32"))]
mod headset;
mod max;
mod station;
mod vault;
use alloc::vec::Vec;
use core::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    ops::{Add, Mul, Sub},
};
#[inline(always)]
fn root(x: f32) -> f32 {
    #[cfg(target_arch = "wasm32")]
    return x.max(0.).sqrt();
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use core::arch::x86_64::*;
        _mm_cvtss_f32(_mm_sqrt_ss(_mm_set_ss(x.max(0.))))
    }
}
#[inline(always)]
fn sq(x: f32) -> f32 {
    x * x
}
#[inline(always)]
fn unit(x: f32) -> f32 {
    x.clamp(0., 1.)
}
#[inline(always)]
fn smooth(x: f32) -> f32 {
    let t = unit(x);
    t * t * (3. - 2. * t)
}
pub(crate) fn sin(mut x: f32) -> f32 {
    if x > PI {
        x -= TAU
    }
    if x < -PI {
        x += TAU
    }
    if x > FRAC_PI_2 {
        x = PI - x
    }
    if x < -FRAC_PI_2 {
        x = -PI - x
    }
    let q = x * x;
    x * (1.
        + q * (-0.16666667
            + q * (0.008333326 + q * (-0.0001984 + q * (0.00000275255 - q * 0.00000002389)))))
}
pub(crate) fn cos(t: f32) -> f32 {
    sin(t + FRAC_PI_2)
}
fn rounded(x: f32) -> f32 {
    let a = root(x.abs());
    (a * root(a)).copysign(x)
}
#[derive(Copy, Clone, Default)]
struct V(f32, f32, f32);
const X: V = V(1., 0., 0.);
const Y: V = V(0., 1., 0.);
const Z: V = V(0., 0., 1.);
impl Add for V {
    type Output = Self;
    #[inline(always)]
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl Sub for V {
    type Output = Self;
    #[inline(always)]
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
}
impl Mul<f32> for V {
    type Output = Self;
    #[inline(always)]
    fn mul(self, k: f32) -> Self {
        Self(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl V {
    #[inline(always)]
    fn dot(self, b: Self) -> f32 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    #[inline(always)]
    fn cross(self, b: Self) -> Self {
        Self(
            self.1 * b.2 - self.2 * b.1,
            self.2 * b.0 - self.0 * b.2,
            self.0 * b.1 - self.1 * b.0,
        )
    }
    #[inline(always)]
    fn norm(self) -> Self {
        self * (1. / root(self.dot(self)).max(1e-6))
    }
    #[inline(never)]
    fn rgb(self) -> u32 {
        let c = |x: f32| x.clamp(0., 255.) as u32;
        (c(self.0) << 16) | (c(self.1) << 8) | c(self.2)
    }
}
#[derive(Clone, Copy)]
enum Finish {
    Tint(u32),
    Studio(u8),
    Cloth,
    Microfiber,
    Earpad,
    Lining,
    Dyed(StationColor),
    Dial,
    Halo,
    Ring,
    Metal,
    Edge,
    Chrome,
    Pivot,
    Pad,
    Mesh,
    Dark,
    Canopy,
    White,
    Gloss,
    Silicone,
    Engraved,
    Port,
    Porcelain,
    Satin,
    Hole,
    Green,
    Enamel,
    Foam,
    Anodized,
    Backlight(f32),
    Filter,
}
#[derive(Clone, Copy)]
struct Swatch {
    cup: V,
    frame: V,
    foam: V,
}
impl Swatch {
    fn from(appearance: Appearance) -> Self {
        use Appearance::*;
        let (cup, frame, foam) = match appearance {
            Silver => (
                V(207., 205., 203.),
                V(236., 235., 232.),
                V(217., 216., 215.),
            ),
            Green => (
                V(177., 194., 170.),
                V(218., 231., 225.),
                V(148., 166., 142.),
            ),
            Pink => (V(230., 153., 149.), V(224., 79., 71.), V(188., 98., 86.)),
            SkyBlue => (V(140., 167., 192.), V(61., 75., 94.), V(90., 107., 128.)),
            Blue => (
                V(143., 165., 175.),
                V(113., 134., 146.),
                V(113., 134., 148.),
            ),
            Midnight => (V(63., 71., 81.), V(40., 47., 54.), V(41., 49., 56.)),
            Purple => (
                V(198., 191., 206.),
                V(182., 176., 195.),
                V(166., 159., 181.),
            ),
            SpaceGray => (V(77., 75., 79.), V(49., 49., 48.), V(46., 45., 46.)),
            _ => (V(143., 146., 152.), V(79., 81., 85.), V(74., 74., 78.)),
        };
        Self { cup, frame, foam }
    }
}
impl Finish {
    fn light(self, n: V, p: V, paint: &Swatch, facing: f32) -> V {
        let n = if n.2 < 0. { n * (-1.) } else { n };
        let key = unit(n.dot(V(-0.49, 0.76, 0.43)));
        let aside = unit(n.dot(V(0.77, 0.32, 0.54)));
        let rim = sq(1. - n.2);
        let broad = unit(n.dot(V(-0.39, 0.44, 0.81)));
        let window = sq(sq(broad));
        let left = sq(sq(sq(unit(n.dot(V(-0.75, 0.41, 0.52))))));
        let strip = sq(sq(sq(sq(unit(n.dot(V(0.70, 0.19, 0.69)))))));
        let sun = sq(sq(sq(sq(sq(unit(n.dot(V(-0.29, 0.53, 0.80))))))));
        let gray = |a: f32| V(a, a, a);
        let bar = |x: f32| sq(unit(1. - x.abs()));
        match self {
            Self::Studio(_) => V::default(), // lit in detail.rs
            Self::Tint(rgb) => {
                let channel = |shift: u32| ((rgb >> shift) & 255) as f32;
                let base = V(channel(16), channel(8), channel(0));
                // Broad softbox, a narrow edge light and a polished highlight.
                base * (0.46 + 0.33 * key + 0.17 * aside + 0.14 * n.2 - 0.07 * rim)
                    + gray(
                        20. * window + 36. * left + 28. * strip + 34. * sun + 13. * rim + 6. * n.1,
                    )
            }
            Self::Cloth => {
                let key = unit(n.dot(V(-0.45, 0.37, 0.82)));
                let sky = unit(n.dot(V(0.78, 0.17, 0.60)));
                V(238., 239., 246.)
                    * (0.624 + 0.266 * key + 0.212 * sky - 0.095 * rim + 0.016 * unit(p.1 * 0.05))
                    + gray(19. * window + 5. * n.1)
            }
            Self::Dyed(color) => {
                let (yarn, thread) = match color {
                    StationColor::Burgundy => (V(101., 25., 44.), V(61., 37., 43.)),
                    StationColor::Graphite => (V(45., 45., 48.), V(42., 43., 47.)),
                    _ => (V(17., 23., 38.), V(22., 26., 38.)),
                };
                let sheen = unit(0.52 + 0.0064 * p.1);
                let silk = 0.35 * sq(n.0) + 0.58 * sq(sheen) + 0.63 * left + 0.49 * strip;
                yarn * (0.51 + 0.33 * n.2 + 0.30 * key + 0.14 * aside + 0.15 * sheen)
                    + thread * (silk * (0.16 + 0.65 * sheen) + 0.45 * rim + 0.65 * unit(n.1))
            }
            Self::Dial | Self::Halo | Self::Ring => {
                let soft = unit((p.0 + 43.) / 86.);
                let light =
                    0.39 * sq(1. - soft) + 0.086 * soft + 0.4 * window + 0.51 * left + 0.47 * rim;
                V(8., 10., 15.) + V(52., 63., 82.) * light + gray(45. * strip + 20. * sun)
            }
            Self::Metal => {
                // Satin aluminium in a long diffuse strip light. A second,
                // softer overhead panel rolls across the dome at each profile.
                let height = unit((p.1 + 92.) / 91.);
                let side = sq(facing);
                let u = n.0 - p.0 * (0.0002 + 0.0016 * side);
                let v = n.1 - (0.10 + 0.13 * side);
                let gloss = unit(1. - sq(u * (1.10 + 0.258 * side)) - sq(v * (1.28 + 0.15 * side)));
                let power = 106. + 64. * height + side * (96. - 135. * height);
                let reflect = sq(gloss) * power * (1. - 1.2 * side * sq(height - 0.357));
                let lift = unit((paint.cup.0 - 78.) * 0.008);
                paint.cup
                    * (0.55 + 0.187 * n.1 + 0.255 * sq(sq(n.2)) + 0.18 * lift
                        - 0.037 * sq(side - 1.) * (1. - height))
                    + gray((reflect + 46. * rim) * (1. - 0.48 * lift))
            }
            Self::Edge => {
                paint.cup * (0.39 + 0.34 * key + 0.15 * n.2 + 0.18 * aside)
                    + gray(13. * rim + 18. * strip + 12. * left + 8. * window)
            }
            Self::Chrome => {
                let stripe = n.0 + 0.15 * n.1;
                let soft = bar((stripe + 0.38) * 2.3) + bar((stripe - 0.67) * 4.);
                gray(38. + 138. * soft + 72. * rim + 43. * n.2 + 64. * window)
            }
            Self::Pivot => {
                let stripe = sq(unit(1. - sq((n.0 + 0.17) * 1.81)));
                gray(18. + 266. * stripe + 53. * rim)
            }
            Self::Pad => {
                let h = unit((p.1 + 92.) / 91.);
                let light = sq(h - 0.54) * 99. + 30. * n.1 + 16.5 * (1. - n.2) + 4. * window - 1.;
                paint.foam * (0.76 + 0.06 * n.2) + gray(light + 2. * sq(facing))
            }
            Self::Mesh => paint.foam * (0.264 + 0.34 * key + 0.19 * aside) + gray(4. * rim),
            Self::Dark => {
                paint.frame * (0.48 + 0.29 * key + 0.14 * aside + 0.315 * n.2)
                    + gray(36. * sq(rim) + 3.5 * window + 0.9 * (1. - sq(facing)))
            }
            Self::Canopy => {
                paint.frame * (0.399 + 0.17 * key + 0.14 * aside + 0.23 * n.2)
                    + gray(
                        8. * rim
                            + 4. * window
                            + 5. * (1. - sq(facing))
                            + 10. * sq(n.1)
                            + 11. * unit((0.46 - n.2) * 3.3),
                    )
            }
            Self::Microfiber | Self::Earpad => {
                let top = unit(n.1 * 0.58 + 0.43);
                let height = unit((p.1 + 83.) * 0.0115);
                let trim = if matches!(self, Self::Earpad) {
                    0.014
                } else {
                    0.
                };
                let value = 0.669 + 0.173 * top + 0.101 * n.2 + 0.066 * key + 0.049 * aside
                    - 0.053 * rim
                    + 0.013 * height
                    + trim;
                let sheen = 9. * window + 11. * strip + 5. * left + 3. * sq(n.1);
                V(228., 229., 235.) * value + gray(sheen)
            }
            Self::Lining => {
                V(128., 128., 141.) * (0.62 + 0.24 * key + 0.13 * aside + 0.16 * n.2)
                    + gray(19. * sq(n.2))
            }
            Self::Gloss | Self::White => {
                let air = if matches!(self, Self::Gloss) { 0. } else { 1. };
                let gradient = unit(0.54 + 0.46 * n.1);
                let k = 0.683 + 0.174 * gradient + 0.110 * n.2 - 0.086 * rim + 0.010 * air;
                let glint = bar((n.0.abs() - 0.62) * 3.75) * unit(1.2 - n.1.abs());
                V(232., 233., 238.) * k
                    + gray(
                        40. * glint
                            + 11. * window
                            + 22. * left
                            + 18. * strip
                            + 35. * sun
                            + 16. * key,
                    )
                    + V(4., 4., 3.) * sq(n.2)
            }
            Self::Silicone => {
                V(241., 241., 245.) * (0.769 + 0.09 * key + 0.082 * n.1 + 0.122 * n.2)
                    + gray(9. * window)
            }
            Self::Porcelain => {
                V(233., 234., 239.) * (0.778 + 0.113 * key + 0.125 * n.2)
                    + gray(10. * strip + 8. * window)
            }
            Self::Satin => {
                V(208., 209., 213.) * (0.74 + 0.14 * key + 0.115 * n.2)
                    + gray(11. * strip + 6. * window)
            }
            Self::Engraved => V(144., 144., 149.) + gray(32. * key + 9. * rim),
            Self::Port => V(20., 21., 24.) + gray(54. * key + 18. * rim + 29. * sun),
            Self::Hole => V(11., 12., 16.) + gray(key * 7. + rim * 7.),
            Self::Green => V(32., 196., 94.) + gray(42. * window),
            Self::Anodized => {
                // Two vertical softboxes keep black metal legible on a dark panel.
                let key = sq(unit(1. - sq((n.0 + 0.61) * 2.32)));
                let fill = sq(unit(1. - sq((n.0 - 0.79) * 3.54)));
                let walls = sq(1. - sq(n.1));
                V(33., 33., 37.)
                    + gray(
                        22. * n.1
                            + 16. * rim
                            + 10. * window
                            + walls * (90. * key + 36. * fill + 14. * n.2),
                    )
            }
            Self::Foam => gray(148. + 19. * n.2 + 19. * key + 10. * n.1),
            Self::Backlight(phase) => {
                let h = unit((p.1 - 15.) / 62. + phase);
                let ice = V(53., 245., 246.);
                let violet = V(127., 109., 254.);
                let pink = V(246., 86., 241.);
                (ice + (violet - ice) * smooth((h - 0.09) * 1.89)
                    + (pink - violet) * smooth((h - 0.49) * 2.29))
                    * (0.42 + 0.69 * n.2)
            }
            Self::Filter => gray(53. + 28. * key + 30. * strip + 13. * n.2),
            Self::Enamel => V(65., 225., 176.) * (0.76 + 0.24 * n.2) + gray(16. * window),
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Vertex {
    uv: V,
    p: V,
    c: V,
}
#[derive(Clone, Copy)]
struct Pixel {
    depth: f32,
    color: u32,
}
#[derive(Default)]
pub(super) struct Buffers {
    depth: Vec<Pixel>,
    grid: Vec<V>,
    verts: Vec<Vertex>,
}
struct Scene {
    clear_shell: bool,
    paint: Swatch,
    size: usize,
    scale: f32,
    lens: f32,
    ox: f32,
    oy: f32,
    a: f32,
    b: f32,
    u: f32,
    v: f32,
    depth: Vec<Pixel>,
    grid: Vec<V>,
    verts: Vec<Vertex>,
}
impl Scene {
    fn new(size: usize, yaw: f32, tilt: f32, scale: f32) -> Self {
        Self::with_buffers(size, yaw, tilt, scale, Buffers::default())
    }
    fn into_buffers(self) -> Buffers {
        Buffers {
            depth: self.depth,
            grid: self.grid,
            verts: self.verts,
        }
    }
    fn with_buffers(size: usize, yaw: f32, tilt: f32, scale: f32, mut buffers: Buffers) -> Self {
        buffers.depth.clear();
        buffers.depth.resize(
            size * size,
            Pixel {
                depth: -500.,
                color: 0,
            },
        );
        Self {
            clear_shell: false,
            paint: Swatch::from(Appearance::Neutral),
            size,
            lens: 1290.,
            scale: size as f32 / 206. * scale,
            ox: size as f32 * 0.5,
            oy: size as f32 * 0.499,
            a: cos(yaw),
            b: sin(yaw),
            u: cos(tilt),
            v: sin(tilt),
            depth: buffers.depth,
            grid: buffers.grid,
            verts: buffers.verts,
        }
    }
    #[inline(always)]
    fn view(&self, p: V) -> V {
        let z = self.a * p.2 - self.b * p.0;
        V(
            self.a * p.0 + self.b * p.2,
            self.u * p.1 - self.v * z,
            self.u * z + self.v * p.1,
        )
    }
    fn patch(&mut self, m: usize, n: usize, f: Finish, shape: &dyn Fn(f32, f32) -> V) {
        self.surface(m, n, f, shape, &|_, _| 1.)
    }
    fn surface(
        &mut self,
        m: usize,
        n: usize,
        f: Finish,
        shape: &dyn Fn(f32, f32) -> V,
        occlusion: &dyn Fn(f32, f32) -> f32,
    ) {
        let w = m + 1;
        self.grid.clear();
        self.verts.clear();
        self.grid.reserve(w * (n + 1));
        self.verts.reserve(w * (n + 1));
        for j in 0..=n {
            let v = j as f32 / n as f32;
            for i in 0..=m {
                self.grid.push(self.view(shape(i as f32 / m as f32, v)))
            }
        }
        for j in 0..=n {
            for i in 0..=m {
                let idx = i + j * w;
                let p = self.grid[idx];
                // Earcup rings repeat their first vertex at the seam. Both copies
                // need a centred tangent or the moving highlight splits in two.
                let du = if (i == 0 || i == m)
                    && matches!(
                        f,
                        Finish::Metal | Finish::Pad | Finish::Earpad | Finish::White | Finish::Edge
                    ) {
                    self.grid[j * w + 1] - self.grid[j * w + m - 1]
                } else {
                    self.grid[idx + usize::from(i < m)] - self.grid[idx - usize::from(i > 0)]
                };
                let dv = self.grid[idx + if j < n { w } else { 0 }]
                    - self.grid[idx - if j > 0 { w } else { 0 }];
                let normal = du.cross(dv).norm();
                let c = f.light(normal, p, &self.paint, self.a)
                    * occlusion(i as f32 / m as f32, j as f32 / n as f32);
                let k = self.scale * self.lens / (self.lens - p.2);

                let uv = match f {
                    Finish::Microfiber | Finish::Foam => {
                        V(i as f32 / m as f32 * 135., j as f32 / n as f32 * 51., 0.)
                    }
                    Finish::Backlight(_) => {
                        V(i as f32 / m as f32 * 66., j as f32 / n as f32 * 32., 0.)
                    }
                    Finish::Filter => V(i as f32 / m as f32 * 46., j as f32 / n as f32 * 66., 0.),
                    Finish::Lining => V(i as f32 / m as f32 * 94., j as f32 / n as f32 * 21., 0.),
                    Finish::Earpad | Finish::Pad => {
                        V(i as f32 / m as f32 * 163., j as f32 / n as f32 * 32.0, 0.)
                    }
                    Finish::Canopy => {
                        let p = shape(i as f32 / m as f32, j as f32 / n as f32);
                        V(58. + p.0 * 0.69, 20. + p.2 * 0.68, 0.)
                    }
                    Finish::Mesh => {
                        let p = shape(i as f32 / m as f32, j as f32 / n as f32);
                        V(51. + p.2 * 0.53, 65. + p.1 * 0.57, 0.)
                    }
                    _ => V(0., 0., 0.),
                };
                self.verts.push(Vertex {
                    uv,
                    p: V(self.ox + p.0 * k, self.oy - p.1 * k, p.2),
                    c,
                });
            }
        }
        for j in 0..n {
            for idx in j * w..j * w + m {
                let (a, b, c, d) = (
                    self.verts[idx],
                    self.verts[idx + 1],
                    self.verts[idx + w],
                    self.verts[idx + w + 1],
                );
                self.triangle(a, b, d, f);
                self.triangle(a, d, c, f)
            }
        }
    }
    fn triangle(&mut self, a: Vertex, b: Vertex, c: Vertex, f: Finish) {
        let u = b.p - a.p;
        let v = c.p - a.p;
        let det = u.0 * v.1 - u.1 * v.0;
        if det.abs() < 0.0001 {
            return;
        }
        let max = self.size;
        let left = ((a.p.0.min(b.p.0).min(c.p.0) as i32).max(0) as usize).min(max);
        let right = ((a.p.0.max(b.p.0).max(c.p.0) as i32).max(0) as usize + 1).min(max);
        let y0 = ((a.p.1.min(b.p.1).min(c.p.1) as i32).max(0) as usize).min(max);
        let y1 = ((a.p.1.max(b.p.1).max(c.p.1) as i32).max(0) as usize + 1).min(max);
        if left >= right || y0 >= y1 {
            return;
        }
        let t = 1. / det;
        let dx = left as f32 + 0.5 - a.p.0;
        let (du, dv) = (v.1 * t, -u.1 * t);
        #[cfg(target_arch = "x86_64")]
        use core::arch::x86_64::*;
        #[cfg(target_arch = "wasm32")]
        let pack = |c: V| c;
        #[cfg(target_arch = "x86_64")]
        // BGR and the unused layer byte. SSE2 is guaranteed on Windows x64.
        let pack = |c: V| unsafe { _mm_set_ps(0., c.0, c.1, c.2) };

        let ua = b.uv - a.uv;
        let ub = c.uv - a.uv;
        // Include the projected footprint. Foreshortened fabric becomes a
        // smooth average instead of an unstable screen-space pattern.
        let gx = ua * du + ub * dv;
        let gy = ub * (u.0 * t) - ua * (v.0 * t);
        let loom = smooth((0.70 - root(gx.dot(gx).max(gy.dot(gy)))) * 2.26);

        let c0 = pack(a.c);
        let c1 = pack(b.c - a.c);
        let c2 = pack(c.c - a.c);
        // End caps contain long thin triangles. Clamp the scanline to the
        // three half planes before visiting pixels, keeping a 1px safety rim.
        let crop = matches!(f, Finish::Studio(_)) && right - left >= 14 && y1 - y0 >= 7;
        let steps = [du, dv, -du - dv];
        let inv = if crop {
            steps.map(|x| if x.abs() > 1e-8 { 1. / x } else { 0. })
        } else {
            [0.; 3]
        };
        for y in y0..y1 {
            let dy = y as i32 as f32 + 0.5 - a.p.1;
            let mut s = (dx * v.1 - dy * v.0) * t;
            let mut q = (dy * u.0 - dx * u.1) * t;
            let (mut start, mut end) = (left, right);
            if crop {
                let base = [s, q, 1. - s - q];
                let mut lo = 0.;
                let mut hi = (right - left) as f32;
                for i in 0..3 {
                    let cut = (-0.00015 - base[i]) * inv[i];
                    if inv[i] > 0. && cut > lo {
                        lo = cut
                    }
                    if inv[i] < 0. && cut < hi {
                        hi = cut
                    }
                }
                if hi < lo - 1. {
                    continue;
                }
                let offset = (lo as usize).saturating_sub(1).min(right - left);
                start += offset;
                end = right.min(left + (hi as usize) + 2);
                s += du * offset as f32;
                q += dv * offset as f32;
            }
            for x in start..end {
                if s >= -0.00015 && q >= -0.00015 && q + s <= 1.00015 {
                    let depth = a.p.2 + u.2 * s + v.2 * q;
                    let pixel = &mut self.depth[y * max + x];
                    if depth > pixel.depth {
                        let mut vent = 0;
                        let noise = match f {
                            Finish::Studio(id) if detail::textured(id) => {
                                let tex = a.uv + ua * s + ub * q;
                                detail::texture(id, tex.0, tex.1, loom)
                            }
                            Finish::Backlight(_)
                            | Finish::Filter
                            | Finish::Foam
                            | Finish::Earpad
                            | Finish::Microfiber
                            | Finish::Lining
                            | Finish::Pad
                            | Finish::Mesh
                            | Finish::Canopy => {
                                let uv = a.uv + ua * s + ub * q;
                                let cx = uv.0 + 0.5 * (uv.1 as usize & 1) as f32;
                                let u = cx - (cx as i32) as f32 - 0.5;
                                let v = uv.1 - (uv.1 as i32) as f32 - 0.5;
                                let hole = unit(1. - (sq(u) * 7.4 + sq(v) * 6.7));
                                let thread = unit(1. - sq((sq(u) + sq(v) - 0.144) * 14.5));
                                match f {
                                    // Average subpixel holes rather than letting the grille
                                    // shimmer across a small moving card. The filter is drawn last.
                                    Finish::Filter | Finish::Backlight(_) => {
                                        let opening = smooth((hole - 0.045) * 2.95);
                                        let coverage = smooth((loom - 0.38) * 1.82);
                                        vent = if matches!(f, Finish::Filter) {
                                            (132. + (opening - 0.36) * (184. * coverage)) as u32
                                        } else {
                                            (177. + (opening - 0.36) * (206. * coverage)) as u32
                                        };
                                        0.
                                    }
                                    Finish::Canopy => {
                                        vent = (3. + loom * (79. * sq(hole) - 4.)).max(0.) as u32;
                                        (thread * 6. - hole * 14.) * loom
                                    }
                                    Finish::Lining => (thread * 6. - hole * 17. + 0.6) * loom,
                                    Finish::Earpad | Finish::Microfiber => {
                                        (thread * 2.8 - hole * 6.9 + 0.8) * loom
                                    }
                                    Finish::Mesh => (thread * 5. - hole * 18. + 1.) * loom,
                                    _ => (thread * 7. - hole * 15. + 1.5) * loom,
                                }
                            }
                            _ => 0.,
                        };
                        #[cfg(target_arch = "wasm32")]
                        let rgb = (c0 + c1 * s + c2 * q + V(noise, noise, noise)).rgb();
                        #[cfg(target_arch = "x86_64")]
                        let rgb = unsafe {
                            // Same operation order and truncation as V::rgb().
                            let p = _mm_add_ps(c0, _mm_mul_ps(c1, _mm_set1_ps(s)));
                            let p = _mm_add_ps(p, _mm_mul_ps(c2, _mm_set1_ps(q)));
                            let p = _mm_add_ps(p, _mm_set1_ps(noise));
                            let p = _mm_min_ps(_mm_max_ps(p, _mm_setzero_ps()), _mm_set1_ps(255.));
                            let ints = _mm_cvttps_epi32(p);
                            let words = _mm_packs_epi32(ints, ints);
                            _mm_cvtsi128_si32(_mm_packus_epi16(words, words)) as u32 & 0xffffff
                        };
                        let mut transmission = 0;
                        let rgb = match f {
                            Finish::Studio(16) => {
                                // Transparent shells are emitted after opaque geometry.
                                // Keep the card background separate until compositing.
                                let pass = (a.uv.2 + ua.2 * s + ub.2 * q).clamp(0., 252.) as u32;
                                let behind = if pixel.depth <= -400. {
                                    256
                                } else {
                                    pixel.color >> 24
                                };
                                transmission = (pass * behind) >> 8;
                                let previous = ((pass - transmission) * 256) / (256 - transmission);
                                fifine::blend(rgb, pixel.color, previous)
                            }
                            Finish::Studio(id) if detail::screen(id) => {
                                let tex = a.uv + ua * s + ub * q;
                                detail::aperture(id, rgb, tex.0, tex.1, loom)
                            }
                            Finish::Backlight(_) => fifine::blend(0x1b1924, rgb, vent),
                            Finish::Filter => {
                                // At a grazing angle the outer screen extends past the barrel.
                                // A dark anodized edge remains visible on either card theme.
                                let through = if pixel.depth <= -400. {
                                    0x242329
                                } else {
                                    pixel.color
                                };
                                fifine::blend(rgb, through, vent)
                            }
                            _ => rgb,
                        };
                        // The spare byte marks visible parts for the station
                        // lighting pass. Hidden triangles never sample the cloth.
                        let layer = match f {
                            Finish::Cloth | Finish::Dyed(_) => 1,
                            Finish::Halo => 2,
                            Finish::Ring => 3,
                            Finish::Canopy => vent,
                            Finish::Studio(16) => transmission,
                            _ => 0,
                        };
                        pixel.color = rgb | (layer << 24);
                        pixel.depth = depth;
                    }
                }
                s += du;
                q += dv;
            }
        }
    }
    fn oval(&mut self, p: V, w: V, h: V, z: V, mat: Finish) {
        self.patch(24, 12, mat, &|i, j| {
            let a = i * TAU;
            let b = (j - 0.5) * 3.136;
            p + (w * cos(a) + z * sin(a)) * cos(b) + h * sin(b)
        })
    }
    fn pipe(&mut self, a: V, b: V, r: f32, material: Finish) {
        let d = b - a;
        let dir = if d.2.abs() > d.0.abs() { X } else { Z };
        let u = d.cross(dir).norm();
        let v = d.cross(u).norm();
        self.patch(16, 1, material, &|i, j| {
            a + d * j + (u * cos(i * TAU) + v * sin(i * TAU)) * r
        })
    }
    fn shells(
        &mut self,
        origin: V,
        u: V,
        v: V,
        normal: V,
        rings: &[(f32, f32, f32)],
        finish: Finish,
        power: bool,
    ) {
        let n = rings.len() - 1;
        let curve = |x: f32| {
            if power {
                0.925 * rounded(x) + 0.075 * x
            } else {
                x
            }
        };
        self.surface(
            52,
            n,
            finish,
            &|i, j| {
                let a = TAU * i;
                let (z, w, h) = rings[(j * n as f32 + 0.5) as usize];
                origin + u * (w * curve(cos(a))) + v * (h * curve(sin(a))) + normal * z
            },
            &|_, j| {
                if matches!(finish, Finish::Earpad) {
                    (0.72 + 0.28 * smooth(j * 5.6)) * (1. - 0.39 * smooth((j - 0.56) * 2.4))
                } else if matches!(finish, Finish::Lining) {
                    0.73 + 0.22 * smooth(j * 2.42)
                } else if matches!(finish, Finish::Pad) {
                    // Ambient occlusion inside the cushion and at its outer seam.
                    (0.71 + 0.29 * smooth(j * 4.8)) * (1. - 0.60 * smooth((j - 0.51) * 3.80))
                } else {
                    1.
                }
            },
        )
    }
    fn composite(
        &self,
        canvas: &mut [u32],
        width: usize,
        x0: usize,
        y0: usize,
        n: usize,
        ss: usize,
    ) {
        let sample = |p: Pixel, background: u32| {
            if p.depth <= -400. {
                background
            } else if self.clear_shell && p.color >> 24 != 0 {
                fifine::blend(p.color, background, p.color >> 24)
            } else {
                p.color
            }
        };
        debug_assert!(ss == 1 || ss == 2);
        debug_assert_eq!(self.size, ss * n);
        let rows = canvas[y0 * width..].chunks_exact_mut(width).take(n);
        for (row, samples) in rows.zip(self.depth.chunks_exact(ss * self.size)) {
            let dest = &mut row[x0..x0 + n];
            if ss == 1 {
                for (dst, &p) in dest.iter_mut().zip(samples) {
                    if p.depth > -400. {
                        *dst = 0xff000000 | sample(p, *dst);
                    }
                }
                continue;
            }
            // Four samples per pixel. The unused byte between red and blue
            // absorbs the carry. Preserve the exact truncation of the average.
            let (top, bottom) = samples.split_at(self.size);
            for ((dst, a), b) in dest
                .iter_mut()
                .zip(top.as_chunks::<2>().0)
                .zip(bottom.as_chunks::<2>().0)
            {
                // An uncovered pixel keeps its background, including the
                // transparent corners of a volume capsule.
                if a[0].depth <= -400.
                    && a[1].depth <= -400.
                    && b[0].depth <= -400.
                    && b[1].depth <= -400.
                {
                    continue;
                }
                let (p, q, r, s) = (
                    sample(a[0], *dst),
                    sample(a[1], *dst),
                    sample(b[0], *dst),
                    sample(b[1], *dst),
                );
                let avg =
                    |mask: u32| (((p & mask) + (q & mask) + (r & mask) + (s & mask)) >> 2) & mask;
                *dst = 0xff000000 | avg(0xff00ff) | avg(0xff00);
            }
        }
    }
}
impl Scene {
    fn product(&mut self, kind: Kind, appearance: Appearance, t: f32, playback: &mut Playback) {
        if let Appearance::Custom(look) = appearance {
            self.community(look);
            return;
        }
        if playback.render(self, kind, appearance, t) {
            return;
        }
        // Always available during the first download and offline.
        let ink = [Finish::White, Finish::Satin, Finish::Lining, Finish::Chrome];
        match kind {
            Kind::Buds => self.pair(20., 23., 38., ink),
            Kind::Phones | Kind::Max => self.cans(33., 41., 16., 13., ink),
            _ => {
                self.case(V::default(), 51., 73., 29., 11., Finish::Port);
                self.driver(V(0., -21., 30.), 39., Finish::Satin, Finish::Dial);
                self.driver(V(0., 43., 30.), 17., Finish::Chrome, Finish::Dial);
            }
        }
    }
}
// A fixed pose of the same model, averaged into a premultiplied DIB.
// Limit the supersampled surface on high-DPI monitors.
pub fn glyph(out: &mut [u32], size: usize, kind: Kind, appearance: Appearance) {
    thumbnail(out, size, kind, appearance, false)
}
pub fn menu_glyph(out: &mut [u32], size: usize, kind: Kind, appearance: Appearance) {
    thumbnail(out, size, kind, appearance, true)
}
fn thumbnail(out: &mut [u32], size: usize, kind: Kind, appearance: Appearance, menu: bool) {
    let mut playback = Playback::default();
    let ss = if size <= 72 { 4 } else { 2 };
    let (turn, tilt, scale) = match kind {
        Kind::Mini | Kind::Tower => (-0.145, 0.25, 1.10),
        Kind::Phones if appearance == Appearance::Vault => (-0.72, 0.025, 0.97),
        Kind::Phones => (-0.55, 0.08, 1.025),
        Kind::Buds => (0.07, 0.05, 1.02),
        Kind::Max => (-0.74, 0.055, 1.04),
        Kind::Speaker if matches!(appearance, Appearance::Fifine(_)) => (-0.83, 0.14, 1.015),
        Kind::Speaker => (-0.32, 0.105, 1.075),
    };
    let (turn, tilt, scale) = if let Appearance::Custom(look) = appearance {
        community::camera(look, 5.4, true)
    } else if menu {
        playback
            .menu_pose(kind, appearance)
            .unwrap_or((turn, tilt, scale))
    } else {
        (turn, tilt, scale)
    };
    let mut scene = Scene::new(size * ss, turn, tilt, scale);
    scene.product(kind, appearance, 5.4, &mut playback);
    let fine =
        size <= 32 && matches!(appearance, Appearance::Custom(look) if look.model.detail.is_some());
    for (i, dest) in out.iter_mut().enumerate() {
        let start = (i / size * scene.size + i % size) * ss;
        let (mut rb, mut g, mut a) = (0u32, 0u32, 0u32);
        for y in 0..ss {
            let offset = start + y * scene.size;
            for p in &scene.depth[offset..offset + ss] {
                if p.depth > -400. {
                    let through = if scene.clear_shell { p.color >> 24 } else { 0 };
                    let ink = if through == 0 {
                        p.color
                    } else {
                        fifine::blend(p.color, 0, through)
                    };
                    rb += ink & 0xff00ff;
                    g += ink & 0xff00;
                    a += (255 * (256 - through)) >> 8;
                }
            }
        }
        let n = (ss * ss) as u32;
        let pixel = ((a / n) << 24) | ((rb / n) & 0xff00ff) | ((g / n) & 0xff00);
        // Keep narrow cables, headbands and mic stands legible below 1 px.
        // All four premultiplied channels get the same coverage correction.
        *dest = if fine {
            let k = 255 - (pixel >> 24);
            u32::from_le_bytes(pixel.to_le_bytes().map(|v| v + ((v as u32 * k) >> 9) as u8))
        } else {
            pixel
        };
    }
}
#[cfg(test)]
pub fn render(
    canvas: &mut [u32],
    width: usize,
    dpi: u32,
    kind: Kind,
    appearance: Appearance,
    t: f32,
) {
    let size = (216 * dpi / 96) as usize;
    render_in(
        canvas,
        width,
        (
            width.saturating_sub(size) / 2,
            (69 * dpi / 96) as usize,
            size,
        ),
        kind,
        appearance,
        t,
    )
}
// Paint a square completely inside the opaque face. Tooltip and card use
// the same camera and materials, but can place the model independently.
#[cfg(any(test, target_arch = "wasm32"))]
pub fn render_in(
    canvas: &mut [u32],
    width: usize,
    rect: (usize, usize, usize),
    kind: Kind,
    appearance: Appearance,
    t: f32,
) {
    render_cached(
        canvas,
        width,
        rect,
        kind,
        appearance,
        t,
        &mut Playback::default(),
    )
}
pub fn render_cached(
    canvas: &mut [u32],
    width: usize,
    rect: (usize, usize, usize),
    kind: Kind,
    appearance: Appearance,
    t: f32,
    playback: &mut Playback,
) {
    let (x, y, size) = rect;
    if size == 0
        || size > width
        || x > width - size
        || y.saturating_add(size) > canvas.len() / width
    {
        return;
    }
    let ss = if size <= 432 { 2 } else { 1 };
    let (turn, tilt, scale) = camera(kind, appearance, t);
    let mut painter = Scene::with_buffers(
        size * ss,
        turn,
        tilt,
        scale,
        core::mem::take(&mut playback.scratch),
    );
    painter.product(kind, appearance, t, playback);
    painter.composite(canvas, width, x, y, size, ss);
    // Only a visible animation owns this storage. Drop it on the last
    // frame even if the user is keeping the card open with the mouse.
    if t < 5.4 {
        playback.scratch = painter.into_buffers();
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) enum WebView {
    Gallery(u32),
    Catalogue(i32),
}

// The gallery draws at the requested pixel density. Its worker keeps only
// scratch buffers across frames, so a new device starts with a fresh camera.
#[cfg(target_arch = "wasm32")]
impl Buffers {
    pub(super) fn render(
        &mut self,
        canvas: &mut [u32],
        edge: usize,
        kind: Kind,
        appearance: Appearance,
        view: WebView,
        (yaw, pitch): (f32, f32),
    ) {
        let mut playback = Playback::default();
        // Only the catalogue settles on the model's stored menu pose.
        // Keep the gallery's original motion and the case's opening sequence.
        const SETTLE: i32 = 650;
        let end = if kind == Kind::Max { 6000 } else { 5400 };
        let (t, progress) = match view {
            WebView::Gallery(ms) => (ms as f32 / 1000., 0.),
            WebView::Catalogue(ms) if ms < 0 || ms >= end => (5.4, 1.),
            WebView::Catalogue(ms) => (
                ms as f32 / 1000.,
                unit((ms - (end - SETTLE)) as f32 / SETTLE as f32),
            ),
        };
        let moving = camera(kind, appearance, t);
        let (turn, tilt, scale) = if progress == 0. {
            moving
        } else {
            let rest = playback.menu_pose(kind, appearance).unwrap_or(moving);
            if progress == 1. {
                rest
            } else {
                let blend = smooth(progress);
                // Max would rotate past the target and then reverse. Ease out
                // from the start of the final arc at its normal angular speed.
                let (heading, remaining) = if kind == Kind::Max {
                    (
                        max::yaw((end - SETTLE) as f32 / 1000.),
                        (1. - progress).powi(7),
                    )
                } else {
                    (moving.0, 1. - blend)
                };
                let delta = (heading - rest.0 + 3. * PI) % TAU - PI;
                (
                    rest.0 + delta * remaining,
                    moving.1 + (rest.1 - moving.1) * blend,
                    moving.2 + (rest.2 - moving.2) * blend,
                )
            }
        };
        let ss = if progress == 1. { 2 } else { 1 };
        // Pitch can expose a longer diagonal than the normal animation.
        // Ease the camera back as the user tilts the product, preserving the
        // original scale at rest and during a level horizontal drag.
        let inset = match (kind, appearance) {
            (_, Appearance::Vault) => 0.23,
            (Kind::Mini | Kind::Tower | Kind::Phones | Kind::Speaker, _) => 0.08,
            _ => 0.025,
        };
        let scale = scale * (1. - inset * smooth(pitch.abs() / 0.45));
        // Keep both sin and cos inside the renderer's single-turn domain.
        let turn = (turn + yaw) % TAU;
        let mut scene =
            Scene::with_buffers(edge * ss, turn, tilt + pitch, scale, core::mem::take(self));
        scene.product(kind, appearance, t, &mut playback);
        scene.composite(canvas, edge, 0, 0, edge, ss);
        *self = scene.into_buffers();
    }
}

fn camera(kind: Kind, appearance: Appearance, t: f32) -> (f32, f32, f32) {
    let buds = kind == Kind::Buds;
    let (turn, tilt, scale) = if let Appearance::Custom(look) = appearance {
        community::camera(look, t, false)
    } else if matches!(appearance, Appearance::Fifine(_)) {
        fifine::angle(t)
    } else if kind == Kind::Speaker {
        (
            0.48 - 1.03 * smooth(t / 3.1) + 0.29 * smooth((t - 3.1) / 2.3),
            0.115,
            1.045,
        )
    } else if matches!(kind, Kind::Mini | Kind::Tower) {
        station::angle(kind, t)
    } else if matches!(appearance, Appearance::Beats(_)) && buds {
        let sweep = smooth(t / 2.74) - smooth((t - 2.74) / 2.64);
        (0.43 - 0.86 * sweep, 0.11 + 0.14 * sweep, 1.015)
    } else if buds {
        (
            0.21 - 0.65 * smooth((t - 0.35) / 1.81) + 0.94 * smooth((t - 2.16) / 1.7)
                - 0.50 * smooth((t - 3.86) / 1.49),
            0.16 - 0.12 * smooth((t - 1.25) / 1.03) + 0.10 * smooth((t - 2.3) / 1.31)
                - 0.12 * smooth((t - 3.61) / 1.74),
            if appearance == Appearance::LongStem {
                0.90
            } else {
                1.015
            },
        )
    } else if appearance == Appearance::Vault {
        vault::angle(t)
    } else if kind == Kind::Phones {
        (
            0.82 - 1.8 * smooth(t / 3.36) + 0.19 * smooth((t - 3.36) / 1.97),
            0.083,
            0.97,
        )
    } else {
        // Constant angular speed. The crown comes into view on the second
        // profile. Keep the same scale during the entire card entrance.
        (max::yaw(t), -0.007, 0.992)
    };
    (
        turn,
        tilt,
        if kind == Kind::Max || matches!(appearance, Appearance::Custom(_)) {
            scale
        } else {
            scale * (0.86 + 0.14 * smooth((t + 0.01) / 0.51))
        },
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_rgb_preserves_clamping_truncation_and_material() {
        for c in [
            V(-50., 55.999, 255.5),
            V(1., 127., 254.),
            V(255., 0., 0.),
            V(f32::NAN, 0., 223.),
        ] {
            let vertex = |x, y| Vertex {
                p: V(x, y, 1.),
                c,
                uv: V::default(),
            };
            let mut scene = Scene::new(4, 0., 0., 1.);
            scene.triangle(
                vertex(0., 0.),
                vertex(3., 0.),
                vertex(0., 3.),
                Finish::Cloth,
            );
            assert_eq!(scene.depth[0].color, c.rgb() | 0x0100_0000);
        }
    }
    #[test]
    fn thumbnail_silhouettes_fit_inside_the_volume_icon() {
        use Appearance::*;
        for (kind, finish) in [
            (Kind::Mini, Station(StationColor::White)),
            (Kind::Tower, Station(StationColor::Navy)),
            (Kind::Speaker, Fifine(crate::models::FifineColor::Black)),
            (Kind::Speaker, Fifine(crate::models::FifineColor::White)),
            (Kind::Phones, Vault),
            (Kind::Phones, Neutral),
            (Kind::Max, SpaceGray),
            (Kind::Buds, Neutral),
            (Kind::Buds, OpenFit),
            (Kind::Buds, LongStem),
            (Kind::Buds, Beats(BeatsStyle::Wire)),
            (Kind::Buds, Beats(BeatsStyle::Hook)),
            (Kind::Buds, Beats(BeatsStyle::Sport)),
        ] {
            for edge in [44, 66, 88] {
                let mut bitmap = vec![0; edge * edge];
                glyph(&mut bitmap, edge, kind, finish);
                assert!(bitmap.iter().any(|p| *p >> 24 > 220));
                let clipped = bitmap
                    .iter()
                    .enumerate()
                    .filter(|(i, p)| {
                        **p >> 24 > 128
                            && (i % edge == 0
                                || i % edge == edge - 1
                                || i / edge == 0
                                || i / edge == edge - 1)
                    })
                    .count();
                assert_eq!(clipped, 0, "{kind:?} {finish:?} edge {edge}");
            }
        }
    }
    #[test]
    #[ignore = "visual check of the model silhouettes and finishes"]
    fn sheets() {
        use Appearance::*;
        let dir = std::path::PathBuf::from(std::env::var_os("TRAYPODS_PREVIEW").unwrap());
        let n = 216;
        let w = n * 4;
        let h = n * 2;
        let turns = [0.33, 0.88, 1.55, 2.06, 2.75, 3.5, 4.21, 5.37];
        let finishes = core::array::from_fn(|i| Station(StationColor::ALL[i % 4]));
        let samples = [1.95, 1.95, 1.95, 1.95, 5.4, 5.4, 5.4, 5.4];
        let mut pixels = vec![0xfffbfbfcu32; w * h];
        for (name, kind, time, swatches) in [
            ("mini-finishes", Kind::Mini, samples, finishes),
            ("tower-finishes", Kind::Tower, samples, finishes),
            (
                "earphones",
                Kind::Buds,
                samples,
                [
                    Beats(BeatsStyle::InEar),
                    Beats(BeatsStyle::Hook),
                    Beats(BeatsStyle::Wing),
                    Beats(BeatsStyle::Wire),
                    Beats(BeatsStyle::Sport),
                    Beats(BeatsStyle::Hook),
                    Beats(BeatsStyle::Wing),
                    Beats(BeatsStyle::Wire),
                ],
            ),
            ("miniature", Kind::Mini, turns, [Neutral; 8]),
            ("midnight", Kind::Tower, turns, [Neutral; 8]),
            ("headset", Kind::Phones, turns, [Vault; 8]),
            ("metal", Kind::Max, turns, [SpaceGray; 8]),
            (
                "paint",
                Kind::Max,
                [5.4; 8],
                [
                    SpaceGray, Silver, Green, SkyBlue, Pink, Blue, Purple, Midnight,
                ],
            ),
            (
                "case",
                Kind::Buds,
                [0.2, 0.45, 0.72, 0.95, 1.35, 2.25, 3.3, 5.33],
                [Neutral; 8],
            ),
            (
                "shapes",
                Kind::Buds,
                [0.25, 1.15, 2.52, 5.3, 0.25, 1.15, 2.52, 5.3],
                [
                    LongStem, LongStem, LongStem, LongStem, OpenFit, OpenFit, OpenFit, OpenFit,
                ],
            ),
        ] {
            for (i, &t) in time.iter().enumerate() {
                let mut data = vec![0xfffbfbfc; 380 * 392];
                render(&mut data, 380, 96, kind, swatches[i], t);
                for row in 0..n {
                    let offset = (i / 4 * n + row) * w + (i % 4) * n;
                    let idx = (69 + row) * 380 + 82;
                    pixels[offset..offset + n].copy_from_slice(&data[idx..idx + n]);
                }
            }
            let (w, h) = (w as i32, h as i32);
            let mut file = b"BM".to_vec();
            for n in [
                54 + w * h * 4,
                0,
                54,
                40,
                w,
                -h,
                0x200001,
                0,
                w * h * 4,
                0,
                0,
                0,
                0,
            ] {
                file.extend(n.to_le_bytes())
            }
            for &px in &pixels {
                file.extend(px.to_le_bytes())
            }
            std::fs::write(dir.join(format!("{name}.bmp")), file).unwrap();
        }
    }
    #[test]
    fn sin_accuracy() {
        for k in -128..=128 {
            let v = k as f32 * TAU / 128.;
            assert!((v.sin() - sin(v)).abs() < 0.00001)
        }
    }
    #[test]
    fn animation_moves_without_clipping() {
        use Appearance::*;
        for (kind, appearance) in [
            (Kind::Mini, Neutral),
            (Kind::Tower, Neutral),
            (Kind::Tower, Station(StationColor::White)),
            (Kind::Tower, Station(StationColor::Graphite)),
            (Kind::Tower, Station(StationColor::Burgundy)),
            (Kind::Mini, Station(StationColor::Navy)),
            (Kind::Mini, Station(StationColor::Graphite)),
            (Kind::Mini, Station(StationColor::Burgundy)),
            (Kind::Max, SpaceGray),
            (Kind::Buds, Neutral),
            (Kind::Buds, OpenFit),
            (Kind::Buds, LongStem),
            (Kind::Phones, Neutral),
            (Kind::Phones, Vault),
            (Kind::Speaker, Fifine(crate::models::FifineColor::Black)),
            (Kind::Speaker, Fifine(crate::models::FifineColor::White)),
            (Kind::Speaker, Neutral),
        ] {
            let mut prev = None;
            for t in [0.25, 1.3, 3.4, 5.4] {
                let mut data = vec![0xffffffff; 380 * 392];
                render(&mut data, 380, 96, kind, appearance, t);
                let mut coverage = 0;
                for (i, &pixel) in data.iter().enumerate() {
                    if pixel != 0xffffffff {
                        let (x, y) = (i % 380, i / 380);
                        assert!(
                            x > 82 && x < 297 && y > 69 && y < 284,
                            "{kind:?} {appearance:?} t={t} x={x} y={y}"
                        );
                        coverage += 1
                    }
                }
                assert!(
                    coverage > 4900,
                    "{kind:?} {appearance:?} t={t} coverage={coverage}"
                );
                if let Some(p) = prev {
                    assert_ne!(coverage, p)
                }
                prev = Some(coverage)
            }
        }
    }
    #[test]
    #[ignore = "full rotation and every clamshell frame, intended for release checks"]
    fn every_frame_fits() {
        use Appearance::*;
        for (kind, appearance) in [
            (Kind::Buds, Beats(BeatsStyle::Wing)),
            (Kind::Buds, Beats(BeatsStyle::InEar)),
            (Kind::Buds, Beats(BeatsStyle::Wire)),
            (Kind::Buds, Beats(BeatsStyle::Sport)),
            (Kind::Buds, Beats(BeatsStyle::Hook)),
            (Kind::Phones, Beats(BeatsStyle::Headband)),
            (Kind::Mini, Neutral),
            (Kind::Tower, Neutral),
            (Kind::Tower, Station(StationColor::White)),
            (Kind::Tower, Station(StationColor::Graphite)),
            (Kind::Tower, Station(StationColor::Burgundy)),
            (Kind::Mini, Station(StationColor::Navy)),
            (Kind::Mini, Station(StationColor::Graphite)),
            (Kind::Mini, Station(StationColor::Burgundy)),
            (Kind::Max, SpaceGray),
            (Kind::Buds, Neutral),
            (Kind::Buds, OpenFit),
            (Kind::Buds, LongStem),
            (Kind::Phones, Vault),
            (Kind::Phones, Neutral),
            (Kind::Speaker, Fifine(crate::models::FifineColor::Black)),
            (Kind::Speaker, Fifine(crate::models::FifineColor::White)),
            (Kind::Speaker, Neutral),
        ] {
            let mut data = vec![0xff102030; 380 * 392];
            let mut extent = (380, 392, 0, 0);
            for ms in (0..5500).step_by(40) {
                data.fill(0xff102030);
                render(&mut data, 380, 96, kind, appearance, ms as f32 * 0.001);
                for (i, &c) in data.iter().enumerate() {
                    if c == 0xff102030 {
                        continue;
                    }
                    let (x, y) = (i % 380, i / 380);
                    assert!(
                        x > 82 && x < 297 && y > 69 && y < 284,
                        "{kind:?} {appearance:?} t={ms} x={x} y={y}"
                    );
                    if kind == Kind::Buds {
                        assert!(
                            y < 266,
                            "case overlaps battery labels at {ms} ms ({x}, {y})"
                        )
                    }
                    extent = (
                        extent.0.min(x),
                        extent.1.min(y),
                        extent.2.max(x),
                        extent.3.max(y),
                    );
                }
            }
            println!("checked {kind:?} {appearance:?} extent {extent:?}");
        }
    }
    #[test]
    fn different_models_drive_different_pixels() {
        use Appearance::*;
        let picture = |kind, appearance| {
            let mut data = vec![0xffffffff; 380 * 392];
            render(&mut data, 380, 96, kind, appearance, 5.4);
            data
        };
        for (kind, a, b) in [
            (Kind::Max, Neutral, SpaceGray),
            (Kind::Max, SpaceGray, Silver),
            (Kind::Max, SkyBlue, Blue),
            (Kind::Buds, Neutral, OpenFit),
            (Kind::Buds, OpenFit, LongStem),
            (Kind::Phones, Neutral, Vault),
            (
                Kind::Speaker,
                Neutral,
                Fifine(crate::models::FifineColor::Black),
            ),
            (
                Kind::Speaker,
                Fifine(crate::models::FifineColor::Black),
                Fifine(crate::models::FifineColor::White),
            ),
            (Kind::Tower, Neutral, Station(StationColor::White)),
            (Kind::Mini, Neutral, Station(StationColor::Navy)),
        ] {
            let x = picture(kind, a);
            let y = picture(kind, b);
            assert!(x.iter().zip(y.iter()).filter(|(a, b)| a != b).count() > 310);
        }
    }
}

#[cfg(test)]
pub(crate) mod fidelity;
