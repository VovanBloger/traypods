use crate::models::StationColor;
#[derive(Clone, Copy, PartialEq, Debug, Eq)]
pub enum Kind {
    Max,
    Buds,
    Phones,
    Mini,
    Tower,
    Speaker,
}
impl Kind {
    pub fn station_default(self) -> Option<StationColor> {
        match self {
            Self::Mini => Some(StationColor::White),
            Self::Tower => Some(StationColor::Navy),
            _ => None,
        }
    }
    pub fn headphone(self) -> bool {
        matches!(self, Self::Phones | Self::Max | Self::Buds)
    }
}
