//! Apple Accessory Protocol (AAP) frames over Classic L2CAP PSM 0x1001.
//! Pure `no_std`, hardware-independent packet codec and session state machine.

pub const PSM_AAP: u16 = 0x1001;

pub const HELLO: [u8; 16] = [
    0x00, 0x00, 0x04, 0x00, 0x01, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
pub const SUBSCRIBE: [u8; 10] = [0x04, 0x00, 0x04, 0x00, 0x0f, 0x00, 0xff, 0xff, 0xff, 0xff];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    Off = 1,
    Cancel = 2,
    Transparent = 3,
    Adaptive = 4,
}

impl Mode {
    pub const fn decode(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::Off),
            2 => Some(Self::Cancel),
            3 => Some(Self::Transparent),
            4 => Some(Self::Adaptive),
            _ => None,
        }
    }

    pub const fn wire(self) -> u8 {
        self as u8
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Обычный режим",
            Self::Cancel => "Шумоподавление",
            Self::Transparent => "Прозрачность",
            Self::Adaptive => "Адаптивный",
        }
    }

    pub const fn menu_label(self) -> &'static str {
        match self {
            Self::Off => "Выкл.",
            Self::Cancel => "Шумоподавление",
            Self::Transparent => "Прозрачность",
            Self::Adaptive => "Адаптивный",
        }
    }

    pub fn set_packet(self) -> [u8; 11] {
        [
            0x04, 0x00, 0x04, 0x00, 0x09, 0x00, 0x0d, self as u8, 0x00, 0x00, 0x00,
        ]
    }
}

/// Product IDs (Apple Bluetooth Vendor 0x004C) that expose AAP noise control.
pub const fn supports_anc(pid: u16) -> bool {
    matches!(
        pid,
        0x200a | 0x201f | 0x202d | 0x200e | 0x2014 | 0x2024 | 0x2027 | 0x201b
    )
}

/// Models with hardware support for Adaptive Audio (mode 4).
pub const fn supports_adaptive(pid: u16) -> bool {
    matches!(pid, 0x2014 | 0x2024 | 0x2027 | 0x201b | 0x202d)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PodCharge {
    pub level: u8,
    pub charging: bool,
    pub disconnected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BatteryReport {
    pub single: Option<PodCharge>,
    pub left: Option<PodCharge>,
    pub right: Option<PodCharge>,
    pub case: Option<PodCharge>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EarState {
    InEar,
    Out,
    InCase,
    Unknown(u8),
}

impl EarState {
    pub const fn decode(raw: u8) -> Self {
        match raw {
            0x00 => Self::InEar,
            0x01 => Self::Out,
            0x02 => Self::InCase,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EarReport {
    pub primary: EarState,
    pub secondary: EarState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AapEvent {
    ListeningMode(Mode),
    InvalidListeningMode(u8),
    Battery(BatteryReport),
    EarDetection(EarReport),
}

pub fn parse_packet(frame: &[u8]) -> Option<AapEvent> {
    if frame.len() < 7 || frame[..4] != [0x04, 0x00, 0x04, 0x00] {
        return None;
    }
    let opcode = u16::from_le_bytes([frame[4], frame[5]]);
    let payload = &frame[6..];
    match opcode {
        0x0009 => {
            if let [0x0d, raw, 0x00, 0x00, 0x00] = payload {
                Some(match Mode::decode(*raw) {
                    Some(m) => AapEvent::ListeningMode(m),
                    None => AapEvent::InvalidListeningMode(*raw),
                })
            } else if payload.first() == Some(&0x0d) {
                Some(AapEvent::InvalidListeningMode(0))
            } else {
                None
            }
        }
        0x0004 => {
            let &count = payload.first()?;
            let entries = &payload[1..];
            let n = usize::from(count);
            if n == 0 || n > 4 || entries.len() < n * 5 {
                return None;
            }
            let mut report = BatteryReport::default();
            for chunk in entries[..n * 5].as_chunks::<5>().0 {
                let kind = chunk[0];
                let pct = chunk[2];
                let status = chunk[3];
                if pct > 100 && status != 0x04 {
                    continue;
                }
                let charge = PodCharge {
                    level: pct.min(100),
                    charging: status == 0x01,
                    disconnected: status == 0x04,
                };
                match kind {
                    0x01 => report.single = Some(charge),
                    0x02 => report.right = Some(charge),
                    0x04 => report.left = Some(charge),
                    0x08 => report.case = Some(charge),
                    _ => {}
                }
            }
            if report.single.is_some()
                || report.left.is_some()
                || report.right.is_some()
                || report.case.is_some()
            {
                Some(AapEvent::Battery(report))
            } else {
                None
            }
        }
        0x0006 => {
            if payload.len() >= 2 {
                Some(AapEvent::EarDetection(EarReport {
                    primary: EarState::decode(payload[0]),
                    secondary: EarState::decode(payload[1]),
                }))
            } else {
                None
            }
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionPhase {
    Closed,
    Starting,
    Ready,
}

#[derive(Clone, Debug, Default)]
pub struct AapState {
    pub pid: u16,
    pub mode: Option<Mode>,
    pub pending_mode: Option<Mode>,
    pub battery: BatteryReport,
    pub ear: Option<EarReport>,
    pub handshake_sent: bool,
    pub subscribed: bool,
}

impl AapState {
    pub fn new(pid: u16) -> Self {
        Self {
            pid,
            ..Default::default()
        }
    }

    pub fn reset(&mut self) {
        self.mode = None;
        self.pending_mode = None;
        self.battery = BatteryReport::default();
        self.ear = None;
        self.handshake_sent = false;
        self.subscribed = false;
    }

    pub fn ingest(&mut self, frame: &[u8]) -> Option<AapEvent> {
        let ev = parse_packet(frame)?;
        match ev {
            AapEvent::ListeningMode(m) => {
                self.mode = Some(m);
                if self.pending_mode == Some(m) {
                    self.pending_mode = None;
                }
            }
            AapEvent::InvalidListeningMode(_) => {
                self.mode = None;
            }
            AapEvent::Battery(b) => {
                if b.single.is_some() {
                    self.battery.single = b.single;
                }
                if b.left.is_some() {
                    self.battery.left = b.left;
                }
                if b.right.is_some() {
                    self.battery.right = b.right;
                }
                if b.case.is_some() {
                    self.battery.case = b.case;
                }
            }
            AapEvent::EarDetection(e) => {
                self.ear = Some(e);
            }
        }
        Some(ev)
    }

    pub fn can_set(&self, target: Mode) -> bool {
        supports_anc(self.pid) && (target != Mode::Adaptive || supports_adaptive(self.pid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_decodes_listening_modes() {
        for (raw, mode) in [
            (1, Mode::Off),
            (2, Mode::Cancel),
            (3, Mode::Transparent),
            (4, Mode::Adaptive),
        ] {
            let pkt = mode.set_packet();
            assert_eq!(pkt, [4, 0, 4, 0, 9, 0, 13, raw, 0, 0, 0]);
            assert_eq!(parse_packet(&pkt), Some(AapEvent::ListeningMode(mode)));
        }
        let mut bad = Mode::Cancel.set_packet();
        bad[9] = 1;
        assert_eq!(parse_packet(&bad), Some(AapEvent::InvalidListeningMode(0)));
        assert_eq!(
            parse_packet(&[4, 0, 4, 0, 9, 0, 13, 99, 0, 0, 0]),
            Some(AapEvent::InvalidListeningMode(99))
        );
    }

    #[test]
    fn parses_battery_and_ear_reports() {
        // Single over-ear AirPods Max at 78%, discharging
        let max_bat = [4, 0, 4, 0, 4, 0, 1, 0x01, 0x01, 78, 0x02, 0x01];
        assert_eq!(
            parse_packet(&max_bat),
            Some(AapEvent::Battery(BatteryReport {
                single: Some(PodCharge {
                    level: 78,
                    charging: false,
                    disconnected: false,
                }),
                left: None,
                right: None,
                case: None,
            }))
        );
        // Pro 2 buds + case
        let pro_bat = [
            4, 0, 4, 0, 4, 0, 3, 0x04, 0x01, 85, 0x02, 0x01, 0x02, 0x01, 90, 0x02, 0x01, 0x08,
            0x01, 55, 0x01, 0x01,
        ];
        let Some(AapEvent::Battery(rep)) = parse_packet(&pro_bat) else {
            panic!("expected battery report");
        };
        assert_eq!(rep.left.unwrap().level, 85);
        assert_eq!(rep.right.unwrap().level, 90);
        assert!(rep.case.unwrap().charging);
        assert_eq!(rep.case.unwrap().level, 55);

        let ear = [4, 0, 4, 0, 6, 0, 0x00, 0x01];
        assert_eq!(
            parse_packet(&ear),
            Some(AapEvent::EarDetection(EarReport {
                primary: EarState::InEar,
                secondary: EarState::Out,
            }))
        );
    }

    #[test]
    fn enforces_adaptive_capability_by_model() {
        let max1 = AapState::new(0x200a);
        assert!(max1.can_set(Mode::Off));
        assert!(max1.can_set(Mode::Cancel));
        assert!(max1.can_set(Mode::Transparent));
        assert!(!max1.can_set(Mode::Adaptive));

        let pro2 = AapState::new(0x2014);
        assert!(pro2.can_set(Mode::Adaptive));
    }
}
