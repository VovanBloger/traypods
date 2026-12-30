//! Text sketches and TPD2 device models. The Windows app and the in-browser
//! preview share this exact parser. No paths, commands, scripts or bitmaps.
use alloc::{
    string::{String, ToString},
    vec::Vec,
};

pub const LIMIT: usize = 4096;
// A TPD2 envelope includes a v1 definition and bounded studio surfaces.
pub const FILE_LIMIT: usize = 64 * 1024;
pub const FINISHES: usize = 12;
pub const PIECES: usize = 24;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shape {
    Box,
    Oval,
    Cylinder,
    Rod,
    Driver,
    Phones,
    Buds,
}

#[derive(Debug, Eq, PartialEq)]
pub struct Part {
    pub shape: Shape,
    pub ink: u8,
    pub a: [i16; 7],
}

#[derive(Debug, Eq, PartialEq)]
pub struct Palette {
    pub label: String,
    pub rgb: [u32; 4],
}

#[derive(Debug, Eq, PartialEq)]
pub struct Model {
    pub name: String,
    pub aliases: Vec<String>,
    pub local: Option<String>,
    pub finishes: Vec<Palette>,
    pub parts: Vec<Part>,
    pub family: Option<Shape>,
    // Conservative fit for any pose. All values are bounded before arithmetic.
    pub extent: [u16; 3],
    pub(crate) detail: Option<alloc::boxed::Box<[u8]>>,
}

// A handle borrows a single parsed model, even for a card with many frames.
#[derive(Clone, Copy, Debug, Eq)]
pub struct Look<'a> {
    pub model: &'a Model,
    pub index: u8,
}
impl PartialEq for Look<'_> {
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self.model, other.model) && self.index == other.index
    }
}

#[derive(Debug, Eq, PartialEq, Clone, Copy)]
#[repr(u8)]
pub enum Issue {
    Size = 1,
    Version,
    Unknown,
    Title,
    Alias,
    Color,
    Duplicate,
    Field,
    Bounds,
    Count,
    Body,
    Incomplete,
    Text,
    Private,
}
pub type Error = (usize, Issue);

// Product text is deliberately a small set of letters, digits and
// punctuation. Exclude control, bidi formatting and markup characters.
fn letter(c: char) -> bool {
    c.is_ascii_alphabetic()
        || matches!(c,
        'À'..='Ö'|'Ø'..='ö'|'ø'..='ʯ'|'Α'..='ω'|'Ѐ'..='ԯ'|
        'א'..='ת'|'ء'..='ي'|'ぁ'..='ヿ'|'一'..='鿿'|'가'..='힣')
}
fn text(s: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&s.chars().count())
        && s.chars()
            .all(|c| letter(c) || c.is_ascii_digit() || " -_.'’()+,·–—".contains(c))
}

fn good_key(key: &str) -> bool {
    // A bare Windows category or a codec is not a product identity.
    !matches!(
        key,
        "speakers"
            | "headphones"
            | "headset"
            | "audio"
            | "bluetooth"
            | "usb audio"
            | "usb audio device"
            | "realtek"
            | "realtek audio"
            | "realtek(r) audio"
            | "realtek high definition audio"
            | "динамики"
            | "наушники"
            | "колонки"
            | "гарнитура"
            | "аудиовыход"
            | "динамики (realtek(r) audio)"
            | "speakers (realtek(r) audio)"
            | "наушники (realtek(r) audio)"
            | "headphones (realtek(r) audio)"
            | "generic"
            | "default"
            | "stereo"
            | "airpods"
            | "airpods max"
            | "airpods pro"
            | "vault white"
            | "станция мини 2"
            | "станция макс"
    ) && key.chars().any(letter)
}

fn palette(input: &str) -> Result<Palette, Issue> {
    let mut rest = input;
    let mut rgb = [0; 4];
    for value in &mut rgb {
        let (h, s) = rest.split_once(' ').ok_or(Issue::Color)?;
        let h = h.strip_prefix('#').unwrap_or(h);
        if h.len() != 6 || !h.as_bytes().iter().all(u8::is_ascii_hexdigit) {
            return Err(Issue::Color);
        }
        *value = u32::from_str_radix(h, 16).map_err(|_| Issue::Color)?;
        rest = s.trim_start();
    }
    if !text(rest, 1, 28) {
        return Err(Issue::Color);
    }
    Ok(Palette {
        label: rest.to_string(),
        rgb,
    })
}

fn part(op: &str, args: &str) -> Result<Part, Issue> {
    use Shape::*;
    let (shape, len) = match op {
        "box" => (Box, 7),
        "oval" => (Oval, 6),
        "cylinder" => (Cylinder, 6),
        "rod" => (Rod, 7),
        "driver" => (Driver, 4),
        "phones" => (Phones, 4),
        "buds" => (Buds, 3),
        _ => return Err(Issue::Unknown),
    };
    let mut fields = args.split_ascii_whitespace();
    let ink = if matches!(shape, Phones | Buds) {
        1
    } else {
        fields
            .next()
            .and_then(|s| s.parse::<u8>().ok())
            .filter(|i| (1..=4).contains(i))
            .ok_or(Issue::Field)?
    };
    let mut a = [0i16; 7];
    for v in &mut a[..len] {
        *v = fields
            .next()
            .and_then(|s| s.parse::<i16>().ok())
            .ok_or(Issue::Field)?;
        if !(-100..=180).contains(v) {
            return Err(Issue::Bounds);
        }
    }
    if fields.next().is_some() {
        return Err(Issue::Field);
    }
    let [x, y, z, w, h, d, r] = a;
    let ok = match shape {
        Phones => {
            (42..=82).contains(&x)
                && (54..=90).contains(&y)
                && (10..=31).contains(&z)
                && (8..=32).contains(&w)
        }
        Buds => (18..=46).contains(&x) && (20..=50).contains(&y) && (0..=50).contains(&z),
        _ if x > 100 || y > 100 || z > 100 => false,
        Rod => w <= 100 && h <= 100 && d <= 100 && (1..=14).contains(&r) && [x, y, z] != [w, h, d],
        Driver => (3..=72).contains(&w),
        _ => w > 0 && h > 0 && d > 0 && (shape != Box || (r >= 0 && r * 2 <= w.min(h))),
    };
    if !ok {
        return Err(Issue::Bounds);
    }
    Ok(Part {
        shape,
        ink: ink - 1,
        a,
    })
}

impl Model {
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        let text = |b: &[u8]| Self::parse(core::str::from_utf8(b).map_err(|_| (0, Issue::Text))?);
        if bytes.len() > FILE_LIMIT {
            return Err((0, Issue::Size));
        }
        let Some(raw) = bytes.strip_prefix(b"TPD2") else {
            return text(bytes);
        };
        let (n, raw) = raw.split_at_checked(2).ok_or((0, Issue::Size))?;
        let len = u16::from_le_bytes([n[0], n[1]]) as usize;
        let (head, detail) = raw.split_at_checked(len).ok_or((0, Issue::Size))?;
        let mut m = text(head)?;
        if !crate::mesh::detail::valid(detail, m.finishes.len()) {
            return Err((0, Issue::Body));
        }
        m.detail = Some(detail.into());
        Ok(m)
    }
    pub fn parse(s: &str) -> Result<Self, Error> {
        if s.len() > LIMIT {
            return Err((0, Issue::Size));
        }
        let mut lines = s.trim_start_matches('\u{feff}').lines().enumerate();
        if lines.next().map(|(_, s)| s.trim()) != Some("traypods 1") {
            return Err((1, Issue::Version));
        }
        let mut model = Self {
            name: String::new(),
            aliases: Vec::new(),
            local: None,
            finishes: Vec::new(),
            parts: Vec::new(),
            family: None,
            extent: [0; 3],
            detail: None,
        };
        for (index, original) in lines {
            let line = original.trim();
            if line.is_empty() {
                continue;
            }
            if line.len() > 320 || original.chars().any(char::is_control) {
                return Err((index + 1, Issue::Text));
            }
            let (op, value) = line.split_once(' ').ok_or((index + 1, Issue::Field))?;
            model
                .line(op, value.trim_start())
                .map_err(|e| (index + 1, e))?;
        }
        if model.name.is_empty() || model.finishes.is_empty() || model.parts.is_empty() {
            return Err((0, Issue::Incomplete));
        }
        Ok(model)
    }

    fn line(&mut self, op: &str, s: &str) -> Result<(), Issue> {
        match op {
            "name" | "match" | "local" => {
                let key = s.to_lowercase();
                // A local binding can name an analogue jack. The catalog never
                // accepts that generic name as a shared product alias.
                if !text(s, 3, 80) || (op != "local" && !good_key(&key)) {
                    return Err(Issue::Alias);
                }
                if op == "local" {
                    if self.local.is_some() {
                        return Err(Issue::Private);
                    }
                    self.local = Some(key);
                    return Ok(());
                }
                if self.aliases.contains(&key) {
                    return Err(Issue::Duplicate);
                }
                if self.aliases.len() >= 7 {
                    return Err(Issue::Count);
                }
                if op == "name" {
                    if !self.name.is_empty() {
                        return Err(Issue::Title);
                    }
                    self.name = s.to_string();
                }
                self.aliases.push(key)
            }
            "color" => {
                if self.finishes.len() >= FINISHES {
                    return Err(Issue::Count);
                }
                let c = palette(s)?;
                if self
                    .finishes
                    .iter()
                    .any(|p| p.label == c.label || p.rgb == c.rgb)
                {
                    return Err(Issue::Duplicate);
                }
                self.finishes.push(c)
            }
            _ => {
                if self.parts.len() >= PIECES {
                    return Err(Issue::Count);
                }
                let part = part(op, s)?;
                let [x, y, z, w, h, d, r] = part.a;
                let size = match part.shape {
                    Shape::Phones | Shape::Buds => {
                        if self.family.is_some() {
                            return Err(Issue::Body);
                        }
                        self.family = Some(part.shape);
                        if part.shape == Shape::Phones {
                            [56 + z, 85, x / 2 + 5]
                        } else {
                            [44 + x / 2, (y + z) / 2 + 3, 22]
                        }
                    }
                    Shape::Rod => [
                        x.abs().max(w.abs()) + r,
                        y.abs().max(h.abs()) + r,
                        z.abs().max(d.abs()) + r,
                    ],
                    Shape::Driver => [x.abs() + w, y.abs() + w, z.abs() + w / 5 + 2],
                    _ => [
                        x.abs() + (w + 1) / 2,
                        y.abs() + (h + 1) / 2,
                        z.abs() + (d + 1) / 2,
                    ],
                };
                for (v, n) in self.extent.iter_mut().zip(size) {
                    *v = (*v).max(n as u16)
                }
                self.parts.push(part)
            }
        }
        Ok(())
    }
    pub fn matches(&self, key: &str) -> bool {
        if let Some(local) = &self.local {
            return local == key;
        }
        self.aliases.iter().any(|s| s == key)
    }
    pub fn look(&self, index: u8) -> Look<'_> {
        Look {
            model: self,
            index: if (index as usize) < self.finishes.len() {
                index
            } else {
                0
            },
        }
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
