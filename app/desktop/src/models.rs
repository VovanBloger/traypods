//! Product numbers and visual choices for Windows renderers.
//! A PID identifies a model. Manual finishes belong to one audio endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationColor {
    White,
    Navy,
    Graphite,
    Burgundy,
}
impl StationColor {
    pub const ALL: [Self; 4] = [Self::White, Self::Navy, Self::Graphite, Self::Burgundy];

    #[cfg(not(target_arch = "wasm32"))]
    pub fn label(self) -> &'static str {
        match self {
            Self::White => tr!(White),
            Self::Navy => tr!(Navy),
            Self::Graphite => tr!(Graphite),
            Self::Burgundy => tr!(Burgundy),
        }
    }
    pub fn token(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Navy => "navy",
            Self::Graphite => "graphite",
            Self::Burgundy => "burgundy",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FifineColor {
    Black,
    White,
}
impl FifineColor {
    pub const ALL: [Self; 2] = [Self::Black, Self::White];

    #[cfg(not(target_arch = "wasm32"))]
    pub fn label(self) -> &'static str {
        match self {
            Self::Black => tr!(Black),
            Self::White => tr!(White),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeatsStyle {
    Headband,
    Wire,
    Hook,
    Sport,
    InEar,
    Wing,
}
// Public Bluetooth product IDs in host byte order. A Beats product shares
// Apple's company ID, but not necessarily the AirPods battery or lid layout.
pub fn beats(pid: u16) -> Option<(&'static str, BeatsStyle)> {
    use BeatsStyle::*;
    Some(match pid {
        0x2003 => ("Powerbeats 3", Sport),
        0x2005 => ("BeatsX", Wire),
        0x2006 => ("Beats Solo 3", Headband),
        0x2009 => ("Beats Studio 3", Headband),
        0x200b => ("Powerbeats Pro", Hook),
        0x200c => ("Beats Solo Pro", Headband),
        0x2010 => ("Beats Flex", Wire),
        0x2011 => ("Beats Studio Buds", InEar),
        0x2012 => ("Beats Fit Pro", Wing),
        0x2016 => ("Beats Studio Buds +", InEar),
        0x201d => ("Powerbeats Pro 2", Hook),
        0x202f => ("Powerbeats Fit", Wing),
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirPods {
    Classic(u8),
    FourAnc,
    FiveWireless,
    Pro,
    Pro2,
    Pro2Usb,
    Pro3,
    Max,
    MaxUsb,
    Max2,
}
// Color numbers are scoped to a product family. They are unrelated to
// the public battery nibbles next to the lid field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Appearance {
    #[default]
    Neutral,
    SpaceGray,
    Silver,
    SkyBlue,
    Pink,
    Green,
    Midnight,
    Blue,
    Purple,
    Vault,
    Fifine(FifineColor),
    LongStem,
    OpenFit,
    Station(StationColor),
    Beats(BeatsStyle),
    Custom(crate::model_file::Look<'static>),
}
impl AirPods {
    pub fn appearance(self, color: Option<u8>) -> Appearance {
        use Appearance::*;
        match (self, color) {
            (Self::Max, Some(0x0f)) => SpaceGray,
            (Self::Max, Some(0x02)) => Pink,
            (Self::Max, Some(0x03)) => SkyBlue,
            (Self::Max, Some(0x31)) => Green,
            (Self::Max, Some(0x00 | 0x06)) => Silver,
            (Self::MaxUsb | Self::Max2, Some(0x12)) => Midnight,
            (Self::MaxUsb, Some(0x54)) | (Self::Max2, Some(0x14)) => Blue,
            (Self::MaxUsb, Some(0x56)) => Purple,
            (Self::Classic(1 | 2), _) => LongStem,
            (Self::Classic(_) | Self::FourAnc | Self::FiveWireless, _) => OpenFit,
            _ => Neutral,
        }
    }
    pub fn from_pid(pid: u16) -> Option<Self> {
        Some(match pid {
            0x2002 => Self::Classic(1),
            0x200f => Self::Classic(2),
            0x2013 => Self::Classic(3),
            0x2019 => Self::Classic(4),
            0x201b => Self::FourAnc,
            0x2036 | 0x2037 => Self::Classic(5),
            0x2030 | 0x2032 => Self::FiveWireless,
            0x200e => Self::Pro,
            0x2014 => Self::Pro2,
            0x2024 => Self::Pro2Usb,
            0x2027 => Self::Pro3,
            0x200a => Self::Max,
            0x201f => Self::MaxUsb,
            0x202d => Self::Max2,
            _ => return None,
        })
    }
    pub fn over_ear(self) -> bool {
        matches!(self, Self::Max | Self::MaxUsb | Self::Max2)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Classic(1) => "AirPods",
            Self::Classic(2) => "AirPods 2",
            Self::Classic(3) => "AirPods 3",
            Self::Classic(4) => "AirPods 4",
            Self::FourAnc => "AirPods 4 ANC",
            Self::Classic(5) => "AirPods 5",
            Self::FiveWireless => "AirPods 5 WCC",
            Self::Classic(_) => "AirPods",
            Self::Pro => "AirPods Pro",
            Self::Pro2 => "AirPods Pro 2",
            Self::Pro2Usb => "AirPods Pro 2 USB-C",
            Self::Pro3 => "AirPods Pro 3",
            Self::Max => "AirPods Max",
            Self::MaxUsb => "AirPods Max USB-C",
            Self::Max2 => "AirPods Max 2",
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn appearance_is_model_specific() {
        use Appearance::*;
        for (wire, result) in [
            (0x0f, SpaceGray),
            (0x02, Pink),
            (0x03, SkyBlue),
            (0x31, Green),
            (0x06, Silver),
        ] {
            assert_eq!(AirPods::Max.appearance(Some(wire)), result);
            assert_eq!(AirPods::MaxUsb.appearance(Some(wire)), Neutral);
            assert_eq!(AirPods::Pro2.appearance(Some(wire)), Neutral);
        }
        assert_eq!(AirPods::Max.appearance(None), Neutral);
        assert_eq!(AirPods::Max.appearance(Some(0xff)), Neutral);
        assert_eq!(AirPods::MaxUsb.appearance(Some(0x12)), Midnight);
        assert_eq!(AirPods::Classic(2).appearance(None), LongStem);
        assert_eq!(AirPods::Classic(4).appearance(None), OpenFit);
    }
    #[test]
    fn product_matrix() {
        for (p, name) in [
            (0x2002, "AirPods"),
            (0x200f, "AirPods 2"),
            (0x2013, "AirPods 3"),
            (0x2019, "AirPods 4"),
            (0x201b, "AirPods 4 ANC"),
            (0x2036, "AirPods 5"),
            (0x2037, "AirPods 5"),
            (0x2030, "AirPods 5 WCC"),
            (0x2032, "AirPods 5 WCC"),
            (0x200e, "AirPods Pro"),
            (0x2014, "AirPods Pro 2"),
            (0x2024, "AirPods Pro 2 USB-C"),
            (0x2027, "AirPods Pro 3"),
            (0x200a, "AirPods Max"),
            (0x201f, "AirPods Max USB-C"),
            (0x202d, "AirPods Max 2"),
        ] {
            let m = AirPods::from_pid(p).unwrap();
            assert_eq!(m.name(), name);
            assert_eq!(m.over_ear(), name.contains("Max"));
        }
        for unknown in [0x2001, 0x2016, 0x2020, 0x2d20, 0x1234] {
            assert!(AirPods::from_pid(unknown).is_none())
        }
    }
}
