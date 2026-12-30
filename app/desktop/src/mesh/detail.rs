//! Studio models. A strip consists of closed cross sections in object space.
//! A fixed budget bounds geometry and projected work before a file is accepted.
//! All material behaviour is defined here, and independent of the catalogue.
use super::*;

struct Read<'a>(&'a [u8]);
impl<'a> Read<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn byte(&mut self) -> Option<usize> {
        Some(self.take(1)?[0] as usize)
    }
    fn short(&mut self) -> Option<usize> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?) as usize)
    }
}
fn short(b: &[u8], i: usize) -> f32 {
    i16::from_le_bytes([b[i], b[i + 1]]) as f32
}
fn vec3(b: &[u8], i: usize) -> V {
    V(short(b, i), short(b, i + 2), short(b, i + 4)) * (1. / 128.)
}

pub(super) fn camera(b: &[u8], t: f32, icon: bool) -> (f32, f32, f32) {
    let yaw = short(b, 0) / 1000.;
    let tilt = short(b, 2) / 1000.;
    let fit = short(b, 4) / 1000.;
    let travel = short(b, 6) / 1000.;
    if icon {
        return (yaw, tilt, fit);
    }
    // Keep the favourite angle at rest. The soft turn passes through
    // the front view without snapping when the user holds a card.
    let swing = smooth((t - 0.12) * 0.365) - smooth((t - 2.86) * 0.395);
    let lift = sin(unit(t / 5.4) * PI);
    (
        yaw + travel * swing,
        tilt + 0.038 * lift,
        fit * (0.896 + 0.104 * smooth((t + 0.03) / 0.57)),
    )
}
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn still(
    pix: &mut [u32],
    n: usize,
    look: crate::model_file::Look<'_>,
    turn: f32,
    tilt: f32,
) {
    let ss = if n <= 512 { 2 } else { 1 };
    let (_, _, fit) = community::camera(look, 5.4, true);
    let mut scene = Scene::new(n * ss, turn % TAU, tilt, fit);
    // The browser inspector allows the user to pitch a case all the way
    // towards the lens, well beyond the opening animation. Fit such views.
    if let Some(bytes) = &look.model.detail {
        let _ = walk(bytes, 0, Some(Draw::Bounds(&mut scene)));
    }
    scene.community(look);
    scene.composite(pix, n, 0, 0, n, ss);
}

const LAST: u8 = 26;
const RECORD: usize = 22;
pub(crate) fn valid(b: &[u8], palettes: usize) -> bool {
    b.len() >= 12 && (b[8] as usize) == palettes && walk(b, 0, None).is_some()
}
pub(super) fn render(scene: &mut Scene, b: &[u8], color: usize) {
    scene.lens = 1870.;
    let _ = walk(b, color, Some(Draw::Paint(scene)));
}
enum Draw<'a> {
    Paint(&'a mut Scene),
    #[cfg(any(test, target_arch = "wasm32"))]
    Bounds(&'a mut Scene),
}
fn walk(bytes: &[u8], color: usize, mut draw: Option<Draw<'_>>) -> Option<()> {
    let mut r = Read(bytes);
    let header = r.take(8)?;
    let palettes = r.byte()?;
    let materials = r.byte()?;
    let groups = r.short()?;
    if short(header, 0).abs() > 3142.
        || short(header, 2).abs() > 850.
        || !(400.0..=1650.).contains(&short(header, 4))
        || short(header, 6).abs() > 3200.
        || palettes == 0
        || palettes > 12
        || color >= palettes
        || !(1..=80).contains(&materials)
        || !(1..=400).contains(&groups)
    {
        return None;
    }
    let stride = 1 + 3 * palettes;
    let ink = r.take(stride * materials)?;
    if !ink.chunks_exact(stride).all(|p| p[0] <= LAST) {
        return None;
    }
    let mut budget = 48_000usize;
    let mut cost = 0.;
    for _ in 0..groups {
        let id = r.byte()?;
        let sides = r.byte()?;
        let count = r.byte()?;
        let flags = r.byte()?;
        let tiles = r.short()? as f32 / 32.;
        if id >= materials
            || flags > 11
            || !(8..=80).contains(&sides)
            || sides % 4 != 0
            || !(2..=96).contains(&count)
            || tiles > 512.
        {
            return None;
        }
        budget = budget.checked_sub(sides * count)?;
        let shade = if flags & 2 != 0 { sides / 2 } else { 1 };
        let slice = r.take(count * (RECORD + shade))?;
        let code = &ink[id * stride..][..stride];
        let rgb = &code[1 + 3 * color..];
        let paint = V(rgb[0] as f32, rgb[1] as f32, rgb[2] as f32);
        let rings = slice.chunks_exact(RECORD + shade);
        #[cfg(any(test, target_arch = "wasm32"))]
        if let Some(Draw::Bounds(s)) = draw.as_mut() {
            for section in rings {
                let p = s.view(vec3(section, 0));
                let u = s.view(vec3(section, 6));
                let v = s.view(vec3(section, 12));
                let rx = section[18] as f32 / 255.;
                let ry = section[19] as f32 / 255.;
                let radius = |a: f32, b: f32| {
                    a.abs() * (1. - rx) + b.abs() * (1. - ry) + root(sq(rx * a) + sq(ry * b))
                };
                let span = (p.0.abs() + radius(u.0, v.0)).max(p.1.abs() + radius(u.1, v.1));
                let z = p.2 + radius(u.2, v.2);
                let limit = (s.size as f32) * 0.471 * (1870. - z) / (1870. * span.max(0.001));
                s.scale = s.scale.min(limit);
            }
            continue;
        }
        if let Some(Draw::Paint(s)) = draw.as_mut() {
            s.strip(rings, sides, tiles, flags, code[0], paint)
        } else {
            // A tiny malicious file must not be able to cover the window
            // thousands of times. Bound both the span and the distance of
            // consecutive rings. No variable-sized allocation in this pass.
            let mag = |p: V| root(p.dot(p));
            let mut prev: Option<(V, V, V, f32, f32, f32)> = None;
            for line in rings {
                let c = vec3(line, 0);
                let u = vec3(line, 6);
                let v = vec3(line, 12);
                let rad = mag(u).max(mag(v));
                if mag(c) > 158. || rad > 142. || line[18] == 0 || line[19] == 0 {
                    return None;
                }
                let cu = if flags & 1 != 0 {
                    line[18] as f32 / 255.
                } else {
                    1.
                };
                let cv = if flags & 1 != 0 {
                    line[19] as f32 / 255.
                } else {
                    1.
                };
                if let Some((x, y, z, rad0, rx, ry)) = prev {
                    let span = rad.max(rad0);
                    let corner = ((rx - cu).abs() * mag(u)).max((ry - cv).abs() * mag(v));
                    let gap = mag(c - x) + (mag(u - y).max(mag(v - z))).max(corner);
                    cost += span * (gap + span / sides as f32) + gap * gap;
                    if cost > 230_000. {
                        return None;
                    }
                }
                prev = Some((c, u, v, rad, cu, cv));
            }
        }
    }
    r.0.is_empty().then_some(())
}

impl Scene {
    #[inline(never)]
    fn strip(
        &mut self,
        rings: core::slice::ChunksExact<'_, u8>,
        m: usize,
        tiles: f32,
        flags: usize,
        id: u8,
        base: V,
    ) {
        let rows = rings.len();
        self.clear_shell |= id == 16;
        let w = m + 1;
        let mut circle = [V::default(); 80];
        let angular = flags & 1 != 0;
        let q = m / 4;
        for (i, p) in circle[..m].iter_mut().enumerate() {
            let a = if angular {
                ((i / q) as f32 + (i % q) as f32 / (q - 1) as f32) * FRAC_PI_2
            } else {
                i as f32 * TAU / m as f32
            };
            *p = V(cos(a), sin(a), 0.);
        }
        self.grid.clear();
        self.grid.reserve(w * rows);
        for line in rings.clone() {
            let p = self.view(vec3(line, 0));
            let u = self.view(vec3(line, 6));
            let v = self.view(vec3(line, 12));
            let rx = line[18] as f32 / 255.;
            let ry = line[19] as f32 / 255.;
            let start = self.grid.len();
            for (i, &V(x, y, _)) in circle[..m].iter().enumerate() {
                let (x, y) = if angular {
                    let dx = if i / q == 1 || i / q == 2 { -1. } else { 1. };
                    let dy = if i / q >= 2 { -1. } else { 1. };
                    ((1. - rx) * dx + rx * x, (1. - ry) * dy + ry * y)
                } else {
                    (x, y)
                };
                self.grid.push(p + u * x + v * y);
            }
            self.grid.push(self.grid[start]);
        }
        self.verts.clear();
        self.verts.reserve(w * rows);
        // Normalize each tangent separately so a long, flat wall does not
        // swallow the shading of the tiny silver chamfer beside it.
        #[inline(always)]
        fn tangent(a: V, b: V) -> V {
            if a.dot(a) < 0.00001 {
                return b;
            }
            if b.dot(b) < 0.00001 {
                return a;
            }
            let v = a.norm() + b.norm();
            if v.dot(v) > 0.000001 {
                v
            } else {
                b
            }
        }
        for (j, line) in rings.enumerate() {
            let y = short(line, 20) / 32.;
            let panel = (21..=24).contains(&id) || id == 26;
            // Equal angles cover the rounded corners only. Distribute stitches
            // by distance for a continuous weave across the four flat sides.
            let wrap = angular && matches!(id, 4..=6 | 11 | 13);
            let mut distances = [0f32; 81];
            let pitch = if wrap {
                for i in 0..m {
                    let v = self.grid[j * w + i + 1] - self.grid[j * w + i];
                    distances[i + 1] = distances[i] + root(v.dot(v));
                }
                tiles / distances[m].max(0.01)
            } else {
                tiles / m as f32
            };
            let center = self.view(vec3(line, 0));
            let plane = if panel {
                [
                    self.view(vec3(line, 6)).norm(),
                    self.view(vec3(line, 12)).norm(),
                ]
            } else {
                [V::default(); 2]
            };
            for i in 0..m {
                let idx = j * w + i;
                let p = self.grid[idx];
                let du = tangent(
                    p - self.grid[if i == 0 { idx + m - 1 } else { idx - 1 }],
                    self.grid[idx + 1] - p,
                );
                let dv = if j == 0 {
                    self.grid[idx + w] - p
                } else if j == rows - 1 {
                    p - self.grid[idx - w]
                } else {
                    tangent(p - self.grid[idx - w], self.grid[idx + w] - p)
                };
                let mut n = du.cross(dv).norm();
                if n.2 < 0. {
                    n = n * (-1.)
                }
                let shade = if flags & 2 == 0 {
                    line[RECORD] as f32 / 255.
                } else {
                    let val = (line[RECORD + i / 2] >> ((i & 1) * 4)) & 15;
                    0.25 + val as f32 * 0.05
                };
                let mut c = illumination(id, base, p, n) * shade;
                if id == 26 {
                    // Light inside a perforated ring. Evaluate the colour per vertex;
                    // the cross-section carries a soft radial intensity envelope.
                    let dir = (p - center).norm().dot(plane[1]);
                    let glow = mix(V(52., 96., 255.), base, smooth(0.5 + 0.58 * dir));
                    let grille = V(31., 32., 37.) * (0.78 + 0.21 * n.2);
                    c = mix(grille, glow, 0.98 * shade);
                }
                if id == 20 {
                    let ca = circle[i].0;
                    let sa = circle[i].1;
                    let radial = (ca * ca - sa * sa) * self.a + 2. * ca * sa * self.b;
                    c = c * (0.91 + 0.32 * radial) + V(1., 1., 1.) * (23. * sq(sq(radial)));
                }
                // Store a linear transform of inverse eye distance. Interpolating
                // raw model z across a tilted display lets the bezel punch through.
                let perspective = self.lens / (self.lens - p.2);
                let k = self.scale * perspective;
                let x = if wrap {
                    distances[i] * pitch
                } else {
                    i as f32 * pitch
                };
                let pass = if id == 16 {
                    glass_transmission(c, n)
                } else {
                    0.
                };
                let uv = if id == 25 {
                    let z = self.u * p.2 - self.v * p.1;
                    let (x, z) = (self.a * p.0 - self.b * z, self.b * p.0 + self.a * z);
                    V(
                        512. + 0.74 * x - 0.38 * z,
                        512. + 0.71 * (self.u * p.1 + self.v * p.2) + 0.51 * z,
                        0.,
                    )
                } else if id == 19 {
                    // Grain wraps around the plank in object coordinates.
                    let z = self.u * p.2 - self.v * p.1;
                    let x0 = self.a * p.0 - self.b * z;
                    let z0 = self.b * p.0 + self.a * z;
                    V(
                        32. + 0.21 * (x0 + z0),
                        4. + 0.023 * (self.u * p.1 + self.v * p.2),
                        0.,
                    )
                } else if panel {
                    let d = p - center;
                    let t = if tiles == 0. { 0.33 } else { tiles * 0.03125 };
                    V(512. + t * d.dot(plane[0]), 512. + t * d.dot(plane[1]), 0.)
                } else {
                    V(x, y, pass)
                };
                self.verts.push(Vertex {
                    uv,
                    p: V(self.ox + p.0 * k, self.oy - p.1 * k, p.2 * perspective),
                    c,
                });
            }
            let mut a = self.verts[j * w];
            if id != 19 && id != 25 && !panel {
                a.uv.0 = tiles;
            }
            self.verts.push(a);
        }
        let f = Finish::Studio(id);
        // Only solids with a known winding can discard their hidden faces.
        // Transparent strips draw the outside of the shell only. Mirrored
        // solid sections reverse the winding, just like opaque parts.
        let winding = if id == 16 {
            (flags >> 2).max(1)
        } else {
            flags >> 2
        };
        let visible = |a: Vertex, b: Vertex, c: Vertex| {
            if winding == 0 {
                return true;
            }
            let det = (b.p.0 - a.p.0) * (c.p.1 - a.p.1) - (c.p.0 - a.p.0) * (b.p.1 - a.p.1);
            (det < 0.) == (winding == 1)
        };
        for j in 0..rows - 1 {
            for k in j * w..j * w + m {
                let (a, b, c, d) = (
                    self.verts[k],
                    self.verts[k + 1],
                    self.verts[k + w],
                    self.verts[k + w + 1],
                );
                if visible(a, b, d) {
                    self.triangle(a, b, d, f)
                }
                if visible(a, d, c) {
                    self.triangle(a, d, c, f)
                }
            }
        }
    }
}

// Soft boxes on the left and above, a long white strip on the right,
// and a flag below the camera. Material numbers match tools/detail/loft.mjs.
fn illumination(id: u8, base: V, p: V, n: V) -> V {
    let white = V(1., 1., 1.);
    let key = unit(n.dot(V(-0.50, 0.735, 0.455)));
    let sky = unit(n.dot(V(0.80, 0.32, 0.51)));
    let broad = sq(sq(unit(n.dot(V(-0.43, 0.45, 0.78)))));
    let upper = sq(sq(sq(unit(n.dot(V(-0.17, 0.79, 0.59))))));
    let strip = sq(sq(sq(sq(unit(n.dot(V(0.78, 0.08, 0.62)))))));
    let kick = sq(sq(sq(sq(unit(n.dot(V(-0.825, 0.075, 0.562)))))));
    let rim = sq(unit(1. - n.2));
    let height = unit((p.1 + 96.) / 192.);
    let solid = 0.516 + 0.29 * key + 0.175 * sky + 0.134 * n.2 + 0.088 * height + 0.033 * n.1;
    let dark = unit(1.36 - (base.0 + base.1 + base.2) * 0.00212);
    let gradient = unit(0.57 + n.1 * 0.55);
    let vertical = sq(unit(1. - sq((n.0 + 0.75) * 6.0))) * unit(1. - sq(n.1 * 1.38));
    let reflector = dark
        * (5.0
            + 4.0 * n.2
            + gradient
                * (20. * kick
                    + 14. * strip
                    + 12. * upper
                    + 22. * rim
                    + 9. * broad
                    + 17. * vertical));
    let soft = 10. * broad + 18. * upper + 15. * kick + 13. * strip + 16. * rim + reflector;
    let wash = V(1.0, 1.007, 1.024);
    match id {
        // Brushed aluminium, polished plastic, chrome.
        1 | 2 | 9 | 16 | 17 | 18 | 20 => {
            let mx = n.0 - 0.00115 * p.0;
            let my = n.1 - 0.00105 * p.1;
            let panel = sq(unit(1. - sq((mx + 0.36) * 1.48) - sq((my - 0.32) * 1.66)));
            let diff = sq(unit(1. - sq((mx - 0.64) * 4.5))) * unit(1. - sq((my - 0.12) * 1.22));
            let left = sq(unit(1. - sq((mx + 0.84) * 6.2))) * unit(1. - sq((my - 0.025) * 1.32));
            let spot = sq(sq(sq(sq(sq(unit(n.dot(V(-0.28, 0.46, 0.842))))))));
            let lamp = diff * 0.68 + left * 1.18 + upper * 0.64 + rim * 0.42;
            match id {
                1 | 20 => {
                    base * (solid * 0.95 - 0.19 * rim)
                        + wash
                            * (15. * panel
                                + 34. * lamp
                                + 19. * broad
                                + 11. * strip
                                + 9. * kick
                                + 0.66 * reflector)
                }
                2 => {
                    base * (solid * 0.84)
                        + wash
                            * (0.40 * reflector
                                + 14. * panel
                                + 33. * lamp
                                + 67. * spot
                                + 36. * strip
                                + 36. * kick
                                + 19. * rim)
                }
                18 => {
                    // Coloured, highly polished metal with a dark studio flag.
                    let band = unit(1. - sq((my - 0.59 + mx * 0.21) * 7.));
                    let ceiling = smooth((my - 0.65 + mx * 0.21) * 11.);
                    let key = smooth((1. - sq((mx + 0.25) * 1.45) - sq((my - 0.06) * 1.86)) * 2.);
                    let side = smooth((1. - sq((mx + 0.48) * 6.1) - sq((my + 0.06) * 1.43)) * 2.);
                    let line = sq(unit(1. - sq((mx + 0.82) * 9.2) - sq(my * 1.52)));
                    let fill = smooth((1. - sq((mx - 0.47) * 8.6) - sq((my - 0.08) * 1.71)) * 2.);
                    let far = smooth((1. - sq((mx - 0.84) * 12.) - sq((my + 0.27) * 1.76)) * 2.);
                    let flag = 1. - 0.41 * band - 0.56 * ceiling;
                    let metal = base * ((0.38 + 0.26 * solid + 0.42 * key - 0.32 * sq(rim)) * flag);
                    metal
                        + wash
                            * (46. * panel
                                + 76. * side
                                + 37. * fill
                                + 41. * lamp
                                + 95. * line
                                + 115. * far
                                + 17. * kick)
                }
                17 => {
                    // Iridescent ceramic or lacquered metal under two soft boxes.
                    let box_a = sq(unit(1. - sq((mx + 0.21) * 1.38) - sq((my - 0.39) * 1.51)));
                    let box_b = sq(unit(1. - sq((mx - 0.72) * 2.38) - sq((my - 0.04) * 1.47)));
                    let cool = V(0.85, 0.93, 1.08);
                    let warm = V(1.05, 0.96, 0.89);
                    base * (solid * 0.87 - 0.20 * unit(1. - sq((my + 0.41) * 4.0)) + 0.12 * rim)
                        + cool
                            * (29. * diff
                                + 44. * left
                                + 58. * box_b
                                + 56. * rim
                                + 9. * reflector * 0.06)
                        + warm * (104. * box_a + 25. * lamp + 25. * spot + 20. * kick)
                }
                16 => {
                    let diagonal = unit(1. - sq((p.0 + 0.58 * p.1 + 145. * n.0 - 63.) * 0.036));
                    let softbox = unit(1. - sq((p.0 - 0.37 * p.1 + 186. * n.0 + 39.) * 0.057));
                    base * (0.405 + 0.152 * solid)
                        + wash
                            * (11. * panel
                                + 119. * lamp
                                + 86. * spot
                                + 82. * vertical
                                + 47. * strip
                                + 60. * sq(diagonal)
                                + 42. * softbox)
                }
                _ => {
                    base * (solid * 0.83 - 0.27 * unit(1. - sq((my + 0.2) * 4.)))
                        + wash * (52. * panel + 84. * lamp + 63. * spot + 44. * kick + 38. * strip)
                }
            }
        }
        // Leather, soft cloth, woven speaker fabric, dark grille.
        3 => {
            base * (solid * 0.99 - 0.08 * rim)
                + wash * (soft * 0.85 + 20. * broad + 6. * upper + 10. * kick + 12. * strip)
        }
        4 | 11 | 12 | 19 | 22 => {
            base * (0.94 * solid + 0.06 * n.2) + white * (0.53 * soft + 7. * key + 5. * sky)
        }
        5 => base * (0.79 * solid + 0.18 * n.2 + 0.04) + white * (0.67 * soft + 2. * key),
        21 | 23 | 24 => base * (solid * 0.87) + wash * (0.43 * soft + 9. * broad),
        6 | 13 => base * solid + wash * (soft * 1.05 + 13. * broad),
        // Behind a perforated metal sleeve. Colour varies in object space
        // around the grille, so the light is stable throughout a turn.
        7 | 14 => V(
            255. * unit(0.14 + 0.86 * n.2),
            base.1 * (0.63 + 0.22 * n.2) + 0.64 * soft,
            0.,
        ),
        8 => base,
        10 => base * (solid * 0.97) + wash * (soft * 0.73 + 8. * broad + 4. * n.2),
        25 => base * (0.67 * solid + 0.12 * n.2) + wash * (0.47 * soft + 4. * upper),
        15 => base * (0.36 + 0.45 * n.2 + 0.12 * key) + wash * (3. * broad),
        _ => base * solid + wash * (soft + 14. * broad + 7. * kick + 6. * strip),
    }
}
#[inline(always)]
pub(super) fn textured(id: u8) -> bool {
    matches!(id,3..=6|10..=13|15|19|21..=26)
}
#[inline(always)]
pub(super) fn screen(id: u8) -> bool {
    matches!(id, 7 | 14)
}
fn frac(a: f32) -> f32 {
    a - a as i32 as f32
}
fn wave(a: f32) -> f32 {
    let x = frac(1024. + a) - 0.5;
    let y = unit(1. - 4. * x * x);
    y * (2. - y) * 2. - 1.
}
#[inline(never)]
pub(super) fn texture(id: u8, x: f32, y: f32, loom: f32) -> f32 {
    if loom <= 0.001 {
        return 0.;
    }
    let u = frac(0.5 * (y as i32 & 1) as f32 + 1024. + x) - 0.5;
    let v = frac(1024. + y) - 0.5;
    let hole = unit(1. - (sq(u) * 6.3 + sq(v) * 6.3));
    let thread = sq(unit(1. - sq((sq(u) + sq(v) - 0.174) * 11.)));
    let val = match id {
        3 => {
            // Fine folds in the rolled edge of the cushion.
            let ripple = wave(x * 0.45 + 0.13 * wave(x * 0.25) + 0.036 * y);
            (thread * 1.3 - hole * 3. + 0.35)
                + ripple * (0.85 + 2.5 * unit(1. - sq((y - 3.6) * 0.24)))
        }
        4 => thread * 4.2 - hole * 12. + 1.7,
        5 => {
            let strand = wave(x + 0.5 * v);
            let warp = wave(y + 0.25 * strand);
            20. * strand + 13. * warp - 48. * hole + 18. * thread - 11.
        }
        6 | 13 => {
            let k = if id == 6 { 1. } else { 0.54 };
            k * (thread * 16. - smooth(hole * 2.15) * 34. + v * 9. + 5.)
        }
        11 => 12. * wave(x + 0.14 * v) + 9. * wave(y) - 20. * hole + thread * 13. - 7.,
        12 => {
            wave(x + 0.21 * wave(y * 0.6 + x * 0.2)) * 5.5 + wave(x * 0.54 + 0.075 * y) * 4.5 - 4.6
        }
        21 => {
            let a = wave(x + 0.79 * y);
            let b = wave(x - 0.79 * y + 0.038);
            42. * a.max(b) + 16. * wave(y + 0.1 * x) - 23. * unit(-a - b) - 21.
        }
        22 => {
            let w = wave(0.52 * x + 0.16 * wave(y * 1.31));
            8. * wave(x + 0.34 * wave(y - 0.59 * w)) + 6. * wave(y - 0.44 * wave(x + w)) - 4. * w
        }
        24 => {
            let stripe = wave(0.48 * y + 0.06 * wave(0.042 * x));
            let warp = wave(x + 0.33 * v);
            let weft = wave(1.9 * y - 0.056 * warp);
            18. * stripe + 16. * warp - 37. * hole + 22. * weft + 4. * thread - 7.
        }
        25 => {
            // Matte open cell foam. Two differently aligned grains avoid
            // the regular perforated-metal pattern on a windscreen.
            let weave = wave(x + 0.22 * wave(y) + 0.16 * wave(1.23 * x + 0.6 * y));
            let speck = wave(y - 0.56 * weave + 0.17 * wave(x - 0.51 * y));
            7. * speck + 4. * weave - 6. * hole - 1.8
        }
        26 => thread * 16. - hole * 77. + v * 11. + 4.,
        23 => thread * 20. - hole * 49. + v * 11. + 2.,
        19 => {
            let ring = x + 0.11 * wave(0.39 * y + 0.052 * x) + 0.27 * wave(0.026 * x - 0.15 * y);
            6. * wave(ring)
                + 8. * wave(0.37 * ring + 0.022 * y)
                + 3.2 * wave(3.3 * ring + 0.18 * y)
                + 5. * wave(0.082 * ring)
        }
        _ => thread * 3. - hole * 8. + 0.6,
    };
    val * loom
}
#[inline(always)]
fn mix(a: V, b: V, t: f32) -> V {
    a + (b - a) * unit(t)
}
pub(super) fn aperture(id: u8, ink: u32, x: f32, y: f32, loom: f32) -> u32 {
    let u = frac(x + 0.5 * (y as i32 & 1) as f32) - 0.5;
    let v = frac(y) - 0.5;
    let dist = (sq(u) + sq(v)) * 0.54 + 0.46 * sq(u.abs().max(v.abs()));
    let opening = 0.475 + (smooth((0.168 - dist) * 13.2) - 0.475) * loom;
    let w = 0.5 + 0.5 * wave(0.027 * x + 0.059 * y);
    let t = unit(y / 18. + 0.16 * w - 0.085);
    let glow = if id == 7 {
        let low = mix(V(250., 52., 211.), V(136., 85., 255.), (t - 0.09) * 2.45);
        let high = mix(
            V(36., 231., 255.),
            V(63., 245., 153.),
            sq(w) * smooth((t - 0.56) * 2.9),
        );
        mix(low, high, (t - 0.42) * 3.2)
    } else {
        V(255., 40., 46.)
    };
    let edge = (ink >> 16 & 255) as f32 / 255.;
    let level = (ink >> 8 & 255) as f32;
    let s = V(level, level * 0.996, level * 1.028);
    let glow = glow * (edge * (0.955 + 0.045 * wave(0.089 * y + 0.02 * x)));
    mix(
        s * (0.88 + 0.21 * u) + glow * 0.097,
        glow + V(6., 6., 6.),
        opening,
    )
    .rgb()
}

#[inline(always)]
fn glass_transmission(light: V, n: V) -> f32 {
    // Fresnel falloff, including the strip lights along the moulded edge.
    let grazing = sq(unit(1. - n.2));
    let reflection = smooth((light.1 - 154.) / 95.);
    227. - 100. * grazing - 109. * reflection
}
