//! Catalogue identities are local. Filenames and requests are never built
//! from Windows device names, endpoint IDs or Bluetooth addresses.
use super::*;
use crate::models::FifineColor;
pub(super) const MAGIC: &[u8; 4] = b"TPM\x01";
pub(super) const MAX_PARTS: usize = 384;
pub(super) const MAX_VERTICES: usize = 8192;
pub(super) const RINGS: usize = 32;
pub(super) const OVAL: u8 = 1;
pub(super) const PIPE: u8 = 2;
pub(super) const SHELL: u8 = 3;
pub(super) const CURVED: u8 = 4;
pub(super) const GRID: u8 = 5;
pub(super) const CASE: u8 = 6;
pub(super) const CRADLE: u8 = 7;
pub(super) const LID: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Family {
    Max = 0,
    Pro = 1,
    Long = 2,
    Open = 3,
    Headband = 4,
    Wire = 5,
    Hook = 6,
    Sport = 7,
    InEar = 8,
    Wing = 9,
    Mini = 10,
    Tower = 11,
    Vault = 12,
    Fifine = 13,
    Monitor = 14,
}
impl Family {
    pub(crate) const ALL: [Self; 15] = [
        Self::Max,
        Self::Pro,
        Self::Long,
        Self::Open,
        Self::Headband,
        Self::Wire,
        Self::Hook,
        Self::Sport,
        Self::InEar,
        Self::Wing,
        Self::Mini,
        Self::Tower,
        Self::Vault,
        Self::Fifine,
        Self::Monitor,
    ];
    pub(crate) fn find(kind: Kind, a: Appearance) -> Option<Self> {
        Some(match a {
            Appearance::Custom(_) => return None,
            Appearance::Fifine(_) => Self::Fifine,
            Appearance::Beats(style) => match style {
                BeatsStyle::Headband => Self::Headband,
                BeatsStyle::Wire => Self::Wire,
                BeatsStyle::Hook => Self::Hook,
                BeatsStyle::Sport => Self::Sport,
                BeatsStyle::InEar => Self::InEar,
                BeatsStyle::Wing => Self::Wing,
            },
            _ => match kind {
                Kind::Mini => Self::Mini,
                Kind::Tower => Self::Tower,
                Kind::Phones if a == Appearance::Vault => Self::Vault,
                Kind::Phones => Self::Headband,
                Kind::Speaker => Self::Monitor,
                Kind::Max => Self::Max,
                Kind::Buds => match a {
                    Appearance::LongStem => Self::Long,
                    Appearance::OpenFit => Self::Open,
                    _ => Self::Pro,
                },
            },
        })
    }
    pub(crate) fn slug(self) -> &'static str {
        match self {
            Self::Max => "airpods-max",
            Self::Pro => "airpods-pro",
            Self::Long => "airpods-classic",
            Self::Open => "airpods-open-fit",
            Self::Headband => "over-ear",
            Self::Wire => "beats-wire",
            Self::Hook => "beats-hook",
            Self::Sport => "beats-sport",
            Self::InEar => "beats-in-ear",
            Self::Wing => "beats-wing",
            Self::Mini => "station-mini-2",
            Self::Tower => "station-max",
            Self::Vault => "ardor-vault-white",
            Self::Fifine => "fifine",
            Self::Monitor => "monitor",
        }
    }
}

// An animation owns exactly one verified model. Dropping the backdrop frees
// its bytes. A miss is retried only after the worker has committed a file.
#[derive(Default)]
pub(crate) struct Playback {
    pub(super) scratch: Buffers,
    key: Option<Family>,
    bytes: Option<Vec<u8>>,
    epoch: u32,
}
impl Playback {
    #[cfg(target_arch = "wasm32")]
    pub(super) fn render(&mut self, scene: &mut Scene, k: Kind, a: Appearance, t: f32) -> bool {
        let Some(f) = Family::find(k, a) else {
            return false;
        };
        let drawn = play(scene, f, a, t, super::bake::fixture(f)).is_some();
        // Fail the Pages frame checks on malformed input instead of
        // silently accepting the generic fallback for the device type.
        #[cfg(traypods_pages)]
        assert!(drawn);
        drawn
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn load(&mut self, kind: Kind, a: Appearance) -> Option<Family> {
        let f = Family::find(kind, a)?;
        let epoch = crate::library::epoch();
        if self.key != Some(f) || (self.bytes.is_none() && self.epoch != epoch) {
            self.key = Some(f);
            self.epoch = epoch;
            self.bytes = crate::library::cached(f);
        }
        Some(f)
    }
    #[cfg(target_arch = "wasm32")]
    pub(super) fn menu_pose(&mut self, kind: Kind, a: Appearance) -> Option<(f32, f32, f32)> {
        let f = Family::find(kind, a)?;
        Data(super::bake::fixture(f))
            .header(f)
            .map(|(_, _, pose)| pose)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn menu_pose(&mut self, kind: Kind, a: Appearance) -> Option<(f32, f32, f32)> {
        let f = self.load(kind, a)?;
        #[cfg(all(feature = "models-local", not(test)))]
        if self.bytes.is_none() {
            self.bytes = crate::library::preview(f);
        }
        let mut data = Data(self.bytes.as_deref()?);
        data.header(f).map(|(_, _, pose)| pose)
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn render(&mut self, scene: &mut Scene, kind: Kind, a: Appearance, t: f32) -> bool {
        let Some(f) = self.load(kind, a) else {
            return false;
        };
        self.bytes
            .as_deref()
            .is_some_and(|bytes| play(scene, f, a, t, bytes).is_some())
    }
}

struct Data<'a>(&'a [u8]);
impl<'a> Data<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (out, tail) = self.0.split_at_checked(n)?;
        self.0 = tail;
        Some(out)
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn scalar(&mut self) -> Option<f32> {
        let x = f32::from_bits(self.word()?);
        (x.abs() <= 512.).then_some(x)
    }
    fn header(&mut self, family: Family) -> Option<(usize, f32, (f32, f32, f32))> {
        if self.take(4)? != MAGIC || self.byte()? != family as u8 {
            return None;
        }
        let n = u16::from_le_bytes(self.take(2)?.try_into().ok()?) as usize;
        let half = self.scalar()?;
        let (yaw, pitch, scale) = (self.scalar()?, self.scalar()?, self.scalar()?);
        if !(1..=MAX_PARTS).contains(&n)
            || yaw.abs() > 3.15
            || pitch.abs() > 1.5
            || !(0.5..=1.40).contains(&scale)
        {
            return None;
        }
        Some((n, half, (yaw, pitch, scale)))
    }
    fn vector(&mut self, bones: &[V]) -> Option<V> {
        let n = self.byte()?;
        if n == 0 {
            return Some(V(self.scalar()?, self.scalar()?, self.scalar()?));
        }
        if n > 6 {
            return None;
        }
        let mut p = V::default();
        for _ in 0..n {
            let v = *bones.get(self.byte()? as usize)?;
            p = p + v * self.scalar()?;
        }
        Some(p)
    }
    fn profile<'b>(
        &mut self,
        buf: &'b mut [(f32, f32, f32); RINGS],
    ) -> Option<&'b [(f32, f32, f32)]> {
        let n = self.byte()? as usize;
        if n < 2 {
            return None;
        }
        let out = buf.get_mut(..n)?;
        for p in out.iter_mut() {
            *p = (self.scalar()?, self.scalar()?, self.scalar()?);
        }
        Some(out)
    }
    fn plane(&mut self, w: usize, h: usize) -> Option<Plane<'a>> {
        let (sx, sy, n) = match self.byte()? {
            0 => (0, 0, 1),
            1 => (1, 0, w),
            2 => (0, 1, h),
            3 => (1, w, w * h),
            _ => return None,
        };
        #[cfg(target_arch = "wasm32")]
        #[cfg(traypods_pages)]
        if !self
            .0
            .get(..n * 4)?
            .chunks_exact(4)
            .all(|bytes| f32::from_le_bytes(bytes.try_into().unwrap()).abs() <= 512.)
        {
            return None;
        }
        Some(Plane {
            sx,
            sy,
            data: self.take(n * 4)?,
        })
    }
}
struct Plane<'a> {
    sx: usize,
    sy: usize,
    data: &'a [u8],
}
impl Plane<'_> {
    fn sample(&self, x: usize, y: usize) -> f32 {
        let at = 4 * (x * self.sx + y * self.sy);
        // x,y are generated by Scene::surface with the same grid dimensions.
        f32::from_le_bytes([
            self.data[at],
            self.data[at + 1],
            self.data[at + 2],
            self.data[at + 3],
        ])
    }
}

fn material(id: u32, c: StationColor, phase: f32) -> Option<Finish> {
    use Finish::*;
    Some(match id {
        1 => Cloth,
        2 => Microfiber,
        3 => Earpad,
        4 => Lining,
        5 => Dyed(c),
        6 => Dial,
        7 => Halo,
        8 => Ring,
        9 => Metal,
        10 => Edge,
        11 => Chrome,
        12 => Pivot,
        13 => Pad,
        14 => Mesh,
        15 => Dark,
        16 => Canopy,
        17 => White,
        18 => Gloss,
        19 => Silicone,
        20 => Engraved,
        21 => Port,
        22 => Porcelain,
        23 => Satin,
        24 => Hole,
        25 => Green,
        26 => Enamel,
        27 => Foam,
        28 => Anodized,
        29 => Backlight(phase),
        30 => Filter,
        0x1000000..=0x1ffffff => Tint(id & 0xffffff),
        _ => return None,
    })
}

// This format describes geometry, not executable commands. It has no paths,
// scripts, nested assets or recursion. Each part has a fixed maximum cost.
// The caller also pins the exact length and SHA-256 before any rendering.
pub(super) fn play(s: &mut Scene, f: Family, a: Appearance, t: f32, data: &[u8]) -> Option<()> {
    let mut d = Data(data);
    let (n, half, _) = d.header(f)?;
    let bones = match f {
        Family::Pro | Family::Long | Family::Open if (30.0..=80.0).contains(&half) => Some(
            earbuds::joints(t, half, f == Family::Long, f == Family::Pro),
        ),
        Family::Pro | Family::Long | Family::Open => return None,
        _ if half != 0. => return None,
        _ => None,
    };
    let bones = bones.as_ref().map_or(&[][..], |v| &v[..]);
    let color = match a {
        Appearance::Station(c) => c,
        _ if f == Family::Mini => StationColor::White,
        _ => StationColor::Navy,
    };
    let pale = if f == Family::Fifine {
        a == Appearance::Fifine(FifineColor::White)
    } else {
        color == StationColor::White
    };
    let phase = if f == Family::Fifine {
        fifine::backlight(t, pale)
    } else {
        0.
    };
    match f {
        Family::Max => s.max_material(a),
        Family::Headband => s.paint = Swatch::from(Appearance::Silver),
        Family::Hook | Family::Wire | Family::Wing | Family::InEar | Family::Sport => {
            s.paint = Swatch::from(Appearance::SpaceGray)
        }
        _ => {}
    }
    let mut profile = [(0., 0., 0.); RINGS];
    for _ in 0..n {
        let part = d.byte()?;
        let normal = d.word()?;
        let light = d.word()?;
        #[cfg(target_arch = "wasm32")]
        #[cfg(traypods_pages)]
        material(if pale { normal } else { light }, color, phase)?;
        let mat = material(if pale { light } else { normal }, color, phase)?;
        match part {
            OVAL => s.oval(
                d.vector(bones)?,
                d.vector(bones)?,
                d.vector(bones)?,
                d.vector(bones)?,
                mat,
            ),
            PIPE => s.pipe(d.vector(bones)?, d.vector(bones)?, d.scalar()?, mat),
            SHELL | CURVED => s.shells(
                d.vector(bones)?,
                d.vector(bones)?,
                d.vector(bones)?,
                d.vector(bones)?,
                d.profile(&mut profile)?,
                mat,
                part == CURVED,
            ),
            CASE if !bones.is_empty() => s.case_body(
                d.vector(bones)?,
                d.vector(bones)?,
                d.vector(bones)?,
                half,
                d.profile(&mut profile)?,
                mat,
            ),
            CRADLE | LID if !bones.is_empty() => s.cradle(
                d.vector(bones)?,
                d.vector(bones)?,
                d.vector(bones)?,
                half,
                part == LID,
            ),
            GRID => {
                let (m, n) = (d.byte()? as usize, d.byte()? as usize);
                let (w, h) = (m + 1, n + 1);
                if m == 0 || n == 0 || w * h > MAX_VERTICES {
                    return None;
                }
                let (x, y, z, o) = (
                    d.plane(w, h)?,
                    d.plane(w, h)?,
                    d.plane(w, h)?,
                    d.plane(w, h)?,
                );
                let index =
                    |u: f32, v: f32| ((u * m as f32 + 0.5) as usize, (v * n as f32 + 0.5) as usize);
                s.surface(
                    m,
                    n,
                    mat,
                    &|u, v| {
                        let (i, j) = index(u, v);
                        V(x.sample(i, j), y.sample(i, j), z.sample(i, j))
                    },
                    &|u, v| {
                        let (i, j) = index(u, v);
                        o.sample(i, j)
                    },
                );
            }
            _ => return None,
        }
    }
    if !d.0.is_empty() {
        return None;
    }
    if matches!(f, Family::Mini | Family::Tower) {
        s.station_lighting(
            if f == Family::Mini {
                Kind::Mini
            } else {
                Kind::Tower
            },
            a,
            t,
        )
    }
    Some(())
}
