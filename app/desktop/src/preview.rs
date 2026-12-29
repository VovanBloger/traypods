//! A small test-only GIF writer for reviewing the actual native animation.
//! Not linked into the tray executable.
use super::{Canvas, Card, Charge, Kind, Panel};
use crate::placement::{CardSize, Position};
use std::{collections::BTreeMap, path::PathBuf, time::Instant};
use windows_sys::Win32::Foundation::RECT;
const W: usize = 460;
const H: usize = 470;
#[test]
#[ignore = "documentation sheet from the actual station materials and camera"]
fn station_finishes() {
    use crate::models::{Appearance, StationColor};
    use windows_sys::Win32::Graphics::Gdi::{GdiFlush, DT_CENTER};
    let dir = PathBuf::from(std::env::var_os("TRAYPODS_PREVIEW").unwrap());
    let dpi = 144;
    let mut sheet = Canvas::new(912, 456, dpi).unwrap();
    let (w, h) = (sheet.width as usize, sheet.height as usize);
    let (width, height) = (380 * 3 / 2, 392 * 3 / 2);
    let mut tile = vec![0u32; width * height];
    let bg = 0xfff8f9fc;
    sheet.pixels().fill(bg);
    for (i, col) in StationColor::ALL.into_iter().enumerate() {
        let left = 16 + i * 220;
        for (kind, top, sec) in [(Kind::Mini, 25usize, 5.4), (Kind::Tower, 220, 1.49)] {
            tile.fill(bg);
            let shadow = if kind == Kind::Mini { 245. } else { 264. };
            for (pos, c) in tile.iter_mut().enumerate() {
                let x = (pos % width) as f32 / 1.5;
                let y = (pos / width) as f32 / 1.5;
                let dx = (x - 190.) / if kind == Kind::Mini { 94.0 } else { 81.0 };
                let dy = (y - shadow) / 13.;
                let a = 0.17 * (1. - dx * dx - dy * dy).max(0.).powi(2);
                *c = 0xff000000 | crate::art::mix(bg & 0xffffff, 0x28304d, a);
            }
            crate::mesh::render(&mut tile, width, dpi, kind, Appearance::Station(col), sec);
            for y in 0..324 {
                let src = (y + 103) * width + 123;
                let dst = (top * 3 / 2 + y) * w + (left + 2) * 3 / 2;
                sheet.pixels()[dst..dst + 324].copy_from_slice(&tile[src..src + 324]);
            }
        }
        sheet.text(
            col.label(),
            left as i32,
            16,
            220,
            32,
            18,
            true,
            0x202126,
            DT_CENTER,
        );
    }
    unsafe {
        GdiFlush();
    }
    let mut file = b"BM".to_vec();
    let (w, h) = (w as i32, h as i32);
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
    for &c in sheet.pixels().iter() {
        file.extend((c | 0xff000000).to_le_bytes());
    }
    std::fs::write(dir.join("Station-Colors.bmp"), file).unwrap();
}
fn bg() -> Vec<u32> {
    let mut out = vec![];
    for y in 0..H {
        for x in 0..W {
            let u = x as f32 / W as f32;
            let v = y as f32 / H as f32;
            let spot = |x: f32, y: f32, w: f32| 1. / (1. + w * ((u - x).powi(2) + (v - y).powi(2)));
            let rgb = crate::art::mix;
            let c = rgb(0xa5c9ef, 0x777dc1, 0.86 * v + 0.19 * u);
            let c = rgb(c, 0xebdcff, 0.9 * spot(0.93, 0.05, 8.));
            let d = v - 0.98 + u * u * 0.6;
            let a = 0.5 + (d * 5.).tanh() * 0.5;
            let c = rgb(c, 0x565aaa, 0.71 * a);
            let c = rgb(c, 0xe8cfff, 0.62 * spot(0.2, 0.91, 12.));
            let c = rgb(c, 0x93ebfc, 0.5 * spot(0.05, 0.33, 23.));
            out.push(c)
        }
    }
    out
}
fn frame(view: &Card, base: &[u32], ms: u64) -> Vec<u32> {
    positioned(
        view,
        base,
        ms,
        view.timeout().saturating_sub(ms),
        CardSize::Large,
        Position::Center,
    )
}
fn positioned(
    view: &Card,
    base: &[u32],
    ms: u64,
    remain: u64,
    size: CardSize,
    pos: Position,
) -> Vec<u32> {
    let mut out = base.to_vec();
    let area = RECT {
        left: 0,
        top: 0,
        right: W as i32,
        bottom: H as i32,
    };
    let mut c = Canvas::draw(view, size.dpi(96, area), ms, &crate::theme::LIGHT).unwrap();
    let f = pos.frame(area, 96, c.width, c.height, ms, remain);
    if f.opacity == 0 {
        return out;
    }
    let width = c.width as usize;
    let pixels = c.pixels();
    for i in 0..f.size.cy {
        let row = (i + f.src.y) as usize * width + f.src.x as usize;
        let dest = (i + f.pos.y) as usize * W + f.pos.x as usize;
        for j in 0..f.size.cx as usize {
            let pix = pixels[row + j];
            let b = &mut out[dest + j];
            let opacity = f.opacity as u32;
            let alpha = 255 - (pix >> 24) * opacity / 255;
            let ch = |n: u32| {
                ((((pix >> n) & 255) * opacity + ((*b >> n) & 255) * alpha + 127) / 255).min(255)
            };
            *b = (ch(16) << 16) | (ch(8) << 8) | ch(0);
        }
    }
    out
}
type RGB = [u8; 3];
fn rgb(c: u32) -> RGB {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
struct Bucket {
    colors: Vec<(RGB, u32)>,
    axis: usize,
    score: f32,
    total: u32,
}
impl Bucket {
    fn from(colors: Vec<(RGB, u32)>) -> Self {
        let mut lo = [255u8; 3];
        let mut hi = [0u8; 3];
        let mut total = 0;
        for (rgb, n) in &colors {
            for k in 0..3 {
                lo[k] = lo[k].min(rgb[k]);
                hi[k] = hi[k].max(rgb[k]);
            }
            total += *n;
        }
        let axis = (0..3).max_by_key(|&k| hi[k] - lo[k]).unwrap();
        let score = (hi[axis] - lo[axis]) as f32 * (total as f32).powf(0.25);
        Self {
            colors,
            axis,
            score,
            total,
        }
    }
    fn bisect(mut self) -> (Self, Self) {
        self.colors.sort_unstable_by_key(|&(c, _)| c[self.axis]);
        let mut half = 0;
        let mut i = 0;
        while i + 1 < self.colors.len() && half * 2 < self.total {
            half += self.colors[i].1;
            i += 1;
        }
        let rest = self.colors.split_off(i);
        (Self::from(self.colors), Self::from(rest))
    }
    fn mean(&self) -> RGB {
        let mut out = [0u64; 3];
        for (c, n) in &self.colors {
            for k in 0..3 {
                out[k] += c[k] as u64 * (*n as u64)
            }
        }
        out.map(|v| ((v + self.total as u64 / 2) / (self.total as u64)) as u8)
    }
}
fn palette(view: &Card, base: &[u32]) -> Vec<RGB> {
    let mut hist = BTreeMap::new();
    for t in [
        0, 80, 240, 500, 820, 1240, 1760, 2020, 2650, 3200, 3950, 4600, 5320, 5800, 6010,
    ] {
        for (i, pix) in frame(view, base, t).into_iter().enumerate().step_by(3) {
            let subject = (115..345).contains(&(i % W)) && (105..335).contains(&(i / W));
            *hist.entry(rgb(pix)).or_insert(0u32) += if subject && t > 180 && t < 5850 {
                18
            } else {
                1
            };
        }
    }
    let mut bins = vec![Bucket::from(hist.into_iter().collect())];
    let mut pal = vec![[0; 3]];
    if view.panel == Panel::Device(Kind::Tower)
        && view.appearance != crate::models::Appearance::Station(crate::models::StationColor::White)
    {
        for n in 4..34 {
            pal.push([n, n + 3, n + 12])
        }
    } else if view.panel == Panel::Device(Kind::Max) {
        for n in (13..=111).step_by(2) {
            pal.push([n, n - 1, n + 2])
        }
    } else {
        for n in (164..=254).step_by(3) {
            pal.push([n, n + 1, (n as u16 + 7).min(255) as u8])
        }
    }
    while bins.len() + pal.len() < 256 {
        let Some((i, _)) = bins
            .iter()
            .enumerate()
            .filter(|(_, b)| b.score > 0.)
            .max_by(|a, b| a.1.score.total_cmp(&b.1.score))
        else {
            break;
        };
        let (a, b) = bins.swap_remove(i).bisect();
        bins.extend([a, b])
    }
    pal.extend(bins.iter().map(Bucket::mean));
    pal.resize(256, [0; 3]);
    pal
}
fn nearest(p: &[RGB], c: u32) -> u8 {
    let rgb = rgb(c);
    p.iter()
        .enumerate()
        .skip(1)
        .min_by_key(|(_, q)| {
            let d = |i: usize| (rgb[i] as i32 - q[i] as i32).pow(2);
            d(0) * 3 + d(1) * 4 + d(2) * 2
        })
        .unwrap()
        .0 as u8
}
#[derive(Default)]
struct Stream {
    data: Vec<u8>,
    acc: u32,
    bits: u8,
}
impl Stream {
    fn push(&mut self, n: u16, size: u8) {
        self.acc |= (n as u32) << self.bits;
        self.bits += size;
        while self.bits >= 8 {
            self.data.push(self.acc as u8);
            self.acc >>= 8;
            self.bits -= 8
        }
    }
    fn encode(self, pixels: impl Iterator<Item = u8>, table: &mut [u16]) -> Vec<u8> {
        let mut s = self;
        table.fill(0);
        let mut bits = 9;
        let mut next = 258u16;
        s.push(256, bits);
        let mut prefix = None;
        for ch in pixels {
            let Some(c) = prefix else {
                prefix = Some(ch as u16);
                continue;
            };
            let entry = c as usize * 256 + ch as usize;
            if table[entry] != 0 {
                prefix = Some(table[entry]);
                continue;
            }
            s.push(c, bits);
            if next == (1 << bits) && bits < 12 {
                bits += 1
            }
            if next < 4096 {
                table[entry] = next;
                next += 1
            } else {
                s.push(256, bits);
                bits = 9;
                next = 258;
                table.fill(0)
            }
            prefix = Some(ch as u16);
        }
        if let Some(code) = prefix {
            s.push(code, bits);
            if next == (1 << bits) && bits < 12 {
                bits += 1
            }
        }
        s.push(257, bits);
        if s.bits != 0 {
            s.data.push(s.acc as u8)
        }
        s.data
    }
}
fn write(view: &Card) -> Vec<u8> {
    encode(view, 6120, |base, t| frame(view, base, t))
}
fn encode(view: &Card, duration: u64, draw: impl Fn(&[u32], u64) -> Vec<u32>) -> Vec<u8> {
    let bg = bg();
    let pal = palette(view, &bg);
    let mut memo = vec![0u8; 1 << 24];
    let mut table = vec![0u16; 4096 * 256];
    let mut stage = vec![0u8; W * H];
    let mut delta = vec![0u8; W * H];
    let mut file = b"GIF89a".to_vec();
    fn word(buf: &mut Vec<u8>, x: usize) {
        buf.extend((x as u16).to_le_bytes())
    }
    word(&mut file, W);
    word(&mut file, H);
    file.extend([0xf7, 0, 0]);
    for color in &pal {
        file.extend(color)
    }
    file.extend(b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00");
    let mut previous = None;
    let mut render = 0;
    let mut frames = 0;
    for t in (0..=duration).step_by(40) {
        let started = Instant::now();
        let pixels = draw(&bg, t);
        render += started.elapsed().as_micros();
        let (mut x0, mut y0, mut x1, mut y1) = (W, H, 0, 0);
        for (i, pix) in pixels.into_iter().enumerate() {
            let c = &mut memo[pix as usize];
            if *c == 0 {
                *c = nearest(&pal, pix)
            }
            let changed = stage[i] != *c;
            delta[i] = if changed { *c } else { 0 };
            if changed {
                stage[i] = *c;
                x0 = x0.min(i % W);
                x1 = x1.max(i % W);
                y0 = y0.min(i / W);
                y1 = y1.max(i / W);
            }
        }
        let delay = if t == duration { 30 } else { 4 };
        if x0 > x1 {
            if let Some(i) = previous {
                file[i] = u8::saturating_add(file[i], delay)
            }
            continue;
        }
        file.extend([0x21, 0xf9, 4, 5]);
        previous = Some(file.len());
        file.extend([delay, 0, 0, 0, 0x2c]);
        for v in [x0, y0, x1 - x0 + 1, y1 - y0 + 1] {
            word(&mut file, v)
        }
        file.extend([0, 8]);
        frames += 1;
        let changes = (y0..=y1).flat_map(|y| delta[y * W + x0..=y * W + x1].iter().copied());
        let bytes = Stream::default().encode(changes, &mut table);
        for sub in bytes.chunks(255) {
            file.push(sub.len() as u8);
            file.extend(sub)
        }
        file.push(0);
    }
    file.push(0x3b);
    println!(
        "preview title={} frames={frames} render_us={} bytes={}",
        view.title,
        render / (1 + duration as u128 / 40),
        file.len()
    );
    file
}
#[test]
#[ignore = "show all seven positions with abbreviated dwell times"]
fn card_settings() {
    use CardSize::*;
    use Position::*;
    let scenes = [
        (Small, Center),
        (Medium, Top),
        (Large, Bottom),
        (Small, TopLeft),
        (Small, TopRight),
        (Small, BottomLeft),
        (Small, BottomRight),
    ];
    let mut c = Card::status("AirPods Max", "Предпросмотр");
    c.panel = Panel::Device(Kind::Max);
    c.appearance = crate::models::Appearance::SpaceGray;
    c.ok = true;
    let total = 1440 * scenes.len() as u64;
    let data = encode(&c, total, |base, t| {
        let Some(&(size, position)) = scenes.get((t / 1440) as usize) else {
            return base.to_vec();
        };
        positioned(&c, base, t % 1440, 1440 - t % 1440, size, position)
    });
    let root = PathBuf::from(std::env::var_os("TRAYPODS_PREVIEW").unwrap());
    std::fs::write(root.join("Card-Positions.gif"), data).unwrap();
}
#[test]
#[ignore = "frame export for reviewing the release animation"]
fn animate() {
    let root = PathBuf::from(std::env::var_os("TRAYPODS_PREVIEW").unwrap());
    use crate::models::Appearance;
    for (k, title, slug, power, appearance) in [
        (
            Kind::Mini,
            "Станция Мини 2",
            "Station-Mini-2",
            None,
            Appearance::Neutral,
        ),
        (
            Kind::Tower,
            "Станция Макс",
            "Station-Max",
            None,
            Appearance::Neutral,
        ),
        (
            Kind::Tower,
            "Станция Макс",
            "Station-Max-White",
            None,
            Appearance::Station(crate::models::StationColor::White),
        ),
        (
            Kind::Max,
            "AirPods Max",
            "AirPods-Max",
            Some(Charge::Estimate(90, None)),
            Appearance::SpaceGray,
        ),
        (
            Kind::Buds,
            "AirPods Pro",
            "AirPods-Pro",
            Some(Charge::Estimate(70, Some(80))),
            Appearance::Neutral,
        ),
        (
            Kind::Phones,
            "Vault White",
            "Vault-White",
            None,
            Appearance::Vault,
        ),
    ] {
        let c = Card {
            panel: Panel::Device(k),
            appearance,
            title: title.into(),
            line: if matches!(k, Kind::Mini | Kind::Tower) {
                "Подключена"
            } else {
                "Подключены"
            }
            .into(),
            power,
            level: Some((42, false)),
            connect: false,
            ok: true,
        };
        std::fs::write(root.join(format!("{slug}.gif")), write(&c)).unwrap();
    }
}
