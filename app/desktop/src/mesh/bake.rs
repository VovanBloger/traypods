//! Offline pack compiler. This module and the actual device meshes are
//! excluded from the desktop executable. Only the resulting data is shared.
use super::{pack::*, *};
use crate::models::FifineColor;
use std::sync::OnceLock;

fn material(f: Finish) -> u32 {
    use Finish::*;
    match f {
        Studio(_) => unreachable!("separate detail data"),
        Cloth => 1,
        Microfiber => 2,
        Earpad => 3,
        Lining => 4,
        Dyed(_) => 5,
        Dial => 6,
        Halo => 7,
        Ring => 8,
        Metal => 9,
        Edge => 10,
        Chrome => 11,
        Pivot => 12,
        Pad => 13,
        Mesh => 14,
        Dark => 15,
        Canopy => 16,
        White => 17,
        Gloss => 18,
        Silicone => 19,
        Engraved => 20,
        Port => 21,
        Porcelain => 22,
        Satin => 23,
        Hole => 24,
        Green => 25,
        Enamel => 26,
        Foam => 27,
        Anodized => 28,
        Backlight(_) => 29,
        Filter => 30,
        Tint(c) => {
            assert!(c <= 0xffffff);
            0x1000000 | c
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Point {
    n: usize,
    terms: [(u8, f32); 6],
}
impl Point {
    pub(super) const fn axis(id: u8) -> Self {
        let mut terms = [(0, 0.); 6];
        terms[0] = (id, 1.);
        Self { n: 1, terms }
    }
}
impl Mul<f32> for Point {
    type Output = Self;
    fn mul(mut self, k: f32) -> Self {
        assert_eq!(self.n, 1);
        self.terms[0].1 *= k;
        self
    }
}
impl Add for Point {
    type Output = Self;
    fn add(mut self, b: Self) -> Self {
        assert_eq!(b.n, 1);
        self.terms[self.n] = b.terms[0];
        self.n += 1;
        self
    }
}
impl Sub for Point {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        self + b * (-1.)
    }
}
pub(super) trait Position {
    fn write(self, bytes: &mut Vec<u8>);
}
impl Position for Point {
    fn write(self, bytes: &mut Vec<u8>) {
        bytes.push(self.n as u8);
        for &(axis, k) in &self.terms[..self.n] {
            bytes.push(axis);
            bytes.extend(k.to_le_bytes());
        }
    }
}
impl Position for V {
    fn write(self, bytes: &mut Vec<u8>) {
        bytes.push(0);
        for x in [self.0, self.1, self.2] {
            bytes.extend(x.to_le_bytes())
        }
    }
}
fn rings(data: &mut Vec<u8>, profile: &[(f32, f32, f32)]) {
    assert!((2..=RINGS).contains(&profile.len()));
    data.push(profile.len() as u8);
    for &(a, b, c) in profile {
        for v in [a, b, c] {
            data.extend(v.to_le_bytes())
        }
    }
}

// Exact f32 planes. Repeated elements, rows and columns cost no extra space.
// Compare the bit patterns, since -0 and +0 are different source values.
fn plane(data: &mut Vec<u8>, w: usize, grid: &[u32]) {
    let constant = grid.iter().all(|v| *v == grid[0]);
    if constant {
        data.push(0);
        data.extend(grid[0].to_le_bytes())
    } else if grid.chunks_exact(w).all(|row| row == &grid[..w]) {
        data.push(1);
        for &x in &grid[..w] {
            data.extend(x.to_le_bytes())
        }
    } else if grid
        .chunks_exact(w)
        .all(|row| row.iter().all(|v| *v == row[0]))
    {
        data.push(2);
        for &x in grid.iter().step_by(w) {
            data.extend(x.to_le_bytes())
        }
    } else {
        data.push(3);
        for &x in grid {
            data.extend(x.to_le_bytes())
        }
    }
}
#[derive(Default)]
pub(super) struct Recorder {
    pub(super) half: f32,
    parts: Vec<(u8, u32, Vec<u8>)>,
}
impl Recorder {
    fn start(&mut self, tag: u8, mat: Finish) -> &mut Vec<u8> {
        self.parts.push((tag, material(mat), Vec::new()));
        &mut self.parts.last_mut().unwrap().2
    }
    pub(super) fn oval<T: Position>(&mut self, p: T, w: T, h: T, z: T, f: Finish) {
        let bytes = self.start(OVAL, f);
        for x in [p, w, h, z] {
            x.write(bytes)
        }
    }
    pub(super) fn pipe<T: Position>(&mut self, a: T, b: T, r: f32, f: Finish) {
        let bytes = self.start(PIPE, f);
        a.write(bytes);
        b.write(bytes);
        bytes.extend(r.to_le_bytes());
    }
    pub(super) fn shells<T: Position>(
        &mut self,
        p: T,
        u: T,
        v: T,
        n: T,
        profile: &[(f32, f32, f32)],
        f: Finish,
        power: bool,
    ) {
        let bytes = self.start(if power { CURVED } else { SHELL }, f);
        for x in [p, u, v, n] {
            x.write(bytes)
        }
        rings(bytes, profile);
    }
    pub(super) fn case_body(
        &mut self,
        p: Point,
        axis: Point,
        across: Point,
        half: f32,
        profile: &[(f32, f32, f32)],
        f: Finish,
    ) {
        assert_eq!(self.half, half);
        let bytes = self.start(CASE, f);
        for x in [p, axis, across] {
            x.write(bytes)
        }
        rings(bytes, profile);
    }
    pub(super) fn cradle(&mut self, p: Point, out: Point, across: Point, half: f32, lid: bool) {
        assert_eq!(self.half, half);
        let bytes = self.start(if lid { LID } else { CRADLE }, Finish::Porcelain);
        for x in [p, out, across] {
            x.write(bytes)
        }
    }
    pub(super) fn patch(&mut self, m: usize, n: usize, mat: Finish, shape: &dyn Fn(f32, f32) -> V) {
        self.surface(m, n, mat, shape, &|_, _| 1.)
    }
    pub(super) fn surface(
        &mut self,
        m: usize,
        n: usize,
        mat: Finish,
        shape: &dyn Fn(f32, f32) -> V,
        occlusion: &dyn Fn(f32, f32) -> f32,
    ) {
        assert!(
            (1..=255).contains(&m) && (1..=255).contains(&n) && (m + 1) * (n + 1) <= MAX_VERTICES
        );
        let data = self.start(GRID, mat);
        data.extend([m as u8, n as u8]);
        let mut channels: [Vec<u32>; 4] = Default::default();
        for j in 0..=n {
            for i in 0..=m {
                let (u, v) = (i as f32 / m as f32, j as f32 / n as f32);
                let V(x, y, z) = shape(u, v);
                for (channel, c) in channels.iter_mut().zip([x, y, z, occlusion(u, v)]) {
                    assert!(c.abs() <= 512.);
                    channel.push(c.to_bits());
                }
            }
        }
        for ch in &channels {
            plane(data, m + 1, ch)
        }
    }
    fn make(f: Family, white: bool) -> Self {
        use Family::*;
        let mut r = Self::default();
        let station = Appearance::Station(if white {
            StationColor::White
        } else {
            StationColor::Navy
        });
        match f {
            Max => r.max(),
            Pro => r.pods(Appearance::Neutral),
            Long => r.pods(Appearance::LongStem),
            Open => r.pods(Appearance::OpenFit),
            Headband => r.beats(BeatsStyle::Headband),
            Wire => r.beats(BeatsStyle::Wire),
            Hook => r.beats(BeatsStyle::Hook),
            Sport => r.beats(BeatsStyle::Sport),
            InEar => r.beats(BeatsStyle::InEar),
            Wing => r.beats(BeatsStyle::Wing),
            Mini => r.station(Kind::Mini, station),
            Tower => r.station(Kind::Tower, station),
            Vault => r.vault(),
            Fifine => r.fifine(
                if white {
                    FifineColor::White
                } else {
                    FifineColor::Black
                },
                0.,
            ),
            Monitor => r.monitor(),
        }
        r
    }
}
fn build(f: Family) -> Vec<u8> {
    let a = Recorder::make(f, false);
    let b = Recorder::make(f, true);
    assert_eq!(a.parts.len(), b.parts.len());
    assert_eq!(a.half, b.half);
    assert!((1..=MAX_PARTS).contains(&a.parts.len()));
    let mut data = MAGIC.to_vec();
    data.push(f as u8);
    data.extend((a.parts.len() as u16).to_le_bytes());
    data.extend(a.half.to_le_bytes());
    // The tray can use a clearer view without changing the animated camera.
    let pose: [f32; 3] = match f {
        Family::Max => [-0.53, 0.045, 1.04],
        Family::Vault => [-0.67, -0.015, 0.96],
        Family::Mini => [-0.13, 0.29, 1.105],
        Family::Tower => [-0.22, 0.185, 1.085],
        Family::Fifine => [-0.79, 0.13, 1.03],
        Family::Monitor => [-0.32, 0.105, 1.075],
        Family::Headband => [-0.55, 0.08, 1.025],
        Family::Wire | Family::InEar | Family::Wing => [0.18, 0.09, 1.39],
        Family::Pro | Family::Open => [0.24, 0.07, 1.105],
        Family::Long => [0.21, 0.052, 1.015],
        _ => [0.15, 0.076, 1.02],
    };
    for x in pose {
        data.extend(x.to_le_bytes())
    }
    for ((part, dark, points), (other, light, check)) in a.parts.into_iter().zip(b.parts) {
        assert_eq!(part, other);
        assert!(
            points == check,
            "{f:?}: geometry unexpectedly depends on the color"
        );
        data.push(part);
        data.extend(dark.to_le_bytes());
        data.extend(light.to_le_bytes());
        data.extend(points)
    }
    #[cfg(target_arch = "wasm32")]
    {
        data
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let packed = crate::library::compression::encode(&data);
        assert_eq!(
            crate::library::compression::decode(&packed).as_deref(),
            Some(data.as_slice())
        );
        packed
    }
}

pub(crate) fn fixture(f: Family) -> &'static [u8] {
    // Pages supplies only changed v1 geometry. The table is generated by
    // tools/pages/base.py. Neither Rust source nor paths come from a pack.
    #[cfg(target_arch = "wasm32")]
    #[cfg(traypods_pages)]
    {
        let packs = include_bytes!(env!("TRAYPODS_PAGES_PACKS"));
        let offset =
            |i: usize| u32::from_le_bytes(packs[4 * i..4 * i + 4].try_into().unwrap()) as usize;
        let data = &packs[offset(f as usize)..offset(f as usize + 1)];
        if !data.is_empty() {
            return data;
        }
    }
    static DATA: [OnceLock<Vec<u8>>; Family::ALL.len()] =
        [const { OnceLock::new() }; Family::ALL.len()];
    DATA[f as usize].get_or_init(|| build(f))
}

#[test]
#[ignore = "offline generation of versioned model files and digest table"]
fn export_catalogue() {
    use std::{fmt::Write, fs, path::PathBuf};
    let dir = PathBuf::from(
        std::env::var_os("TRAYPODS_MODELS").expect("dedicated output folder for data files"),
    );
    let folder = dir.join("v1");
    fs::create_dir_all(&folder).unwrap();
    let mut entries = String::from(
        "// Generated by mesh::bake::export_catalogue. Geometry is stored separately.\n[\n",
    );
    let mut total = 0;
    for f in Family::ALL {
        let bytes = fixture(f);
        let digest = crate::update::hash(bytes).unwrap();
        assert!(bytes.len() <= crate::library::MAX_SIZE);
        let key = crate::library::filename(f, &digest);
        fs::write(folder.join(&key), bytes).unwrap();
        writeln!(
            entries,
            "    ({}, {:?}), // {}",
            bytes.len(),
            digest,
            f.slug()
        )
        .unwrap();
        total += bytes.len();
        println!("{f:?}: {} bytes | {key}", bytes.len());
    }
    entries.push_str("]\n");
    fs::write(dir.join("fingerprints.rs"), entries).unwrap();
    println!("total: {total} bytes");
}

#[test]
fn catalogue_is_current() {
    for f in Family::ALL {
        assert!(crate::library::verified(f, fixture(f)), "stale model {f:?}");
    }
}
