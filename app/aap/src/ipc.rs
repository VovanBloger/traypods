//! Fixed operations between a local TrayPods client and the accessory engine.
//! No raw Bluetooth, USB or driver commands in this interface.
use crate::protocol::Mode;
use alloc::vec::Vec;
const MAGIC: [u8; 3] = [b'T', b'A', 1];
pub const FLAG_CONNECTED: u8 = 1 << 0;
pub const FLAG_ENCRYPTED: u8 = 1 << 1;
pub const FLAG_AAP_OPEN: u8 = 1 << 2;
pub const FLAG_ADAPTIVE: u8 = 1 << 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum IpcError {
    NotReady = 1,
    NotConnected = 2,
    Unsupported = 3,
    Timeout = 4,
    Busy = 5,
    Rejected = 6,
}

impl IpcError {
    pub const fn decode(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::NotReady),
            2 => Some(Self::NotConnected),
            3 => Some(Self::Unsupported),
            4 => Some(Self::Timeout),
            5 => Some(Self::Busy),
            6 => Some(Self::Rejected),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Ping,
    Query { bd_addr: u64, pid: u16 },
    SetMode { bd_addr: u64, pid: u16, mode: Mode },
    Subscribe { bd_addr: u64, pid: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceSnapshot {
    pub bd_addr: u64,
    pub pid: u16,
    pub flags: u8,
    pub mode: Option<Mode>,
    pub left_bat: Option<u8>,
    pub right_bat: Option<u8>,
    pub case_bat: Option<u8>,
    pub ear_flags: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    Status {
        proxy_ready: bool,
        adapter_vid: u16,
        adapter_pid: u16,
        active_links: u8,
    },
    DeviceState(DeviceSnapshot),
    Error(IpcError),
}

impl Request {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16);
        out.extend_from_slice(&MAGIC);
        match *self {
            Self::Ping => out.push(0x01),
            Self::Query { bd_addr, pid } => {
                out.push(0x02);
                write_addr(&mut out, bd_addr);
                out.extend_from_slice(&pid.to_le_bytes());
            }
            Self::SetMode { bd_addr, pid, mode } => {
                out.push(0x03);
                write_addr(&mut out, bd_addr);
                out.extend_from_slice(&pid.to_le_bytes());
                out.push(mode.wire());
            }
            Self::Subscribe { bd_addr, pid } => {
                out.push(0x04);
                write_addr(&mut out, bd_addr);
                out.extend_from_slice(&pid.to_le_bytes());
            }
        }
        out
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < 4 || buf[..3] != MAGIC {
            return None;
        }
        match buf[3] {
            0x01 if buf.len() == 4 => Some(Self::Ping),
            0x02 if buf.len() == 12 => Some(Self::Query {
                bd_addr: read_addr(&buf[4..10]),
                pid: u16::from_le_bytes([buf[10], buf[11]]),
            }),
            0x03 if buf.len() == 13 => Some(Self::SetMode {
                bd_addr: read_addr(&buf[4..10]),
                pid: u16::from_le_bytes([buf[10], buf[11]]),
                mode: Mode::decode(buf[12])?,
            }),
            0x04 if buf.len() == 12 => Some(Self::Subscribe {
                bd_addr: read_addr(&buf[4..10]),
                pid: u16::from_le_bytes([buf[10], buf[11]]),
            }),
            _ => None,
        }
    }
}

impl Response {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(20);
        out.extend_from_slice(&MAGIC);
        match *self {
            Self::Status {
                proxy_ready,
                adapter_vid,
                adapter_pid,
                active_links,
            } => {
                out.push(0x81);
                out.push(u8::from(proxy_ready));
                out.extend_from_slice(&adapter_vid.to_le_bytes());
                out.extend_from_slice(&adapter_pid.to_le_bytes());
                out.push(active_links);
            }
            Self::DeviceState(s) => {
                out.push(0x82);
                write_addr(&mut out, s.bd_addr);
                out.extend_from_slice(&s.pid.to_le_bytes());
                out.push(s.flags);
                out.push(s.mode.map_or(0, Mode::wire));
                out.push(s.left_bat.map_or(255, |v| v.min(100)));
                out.push(s.right_bat.map_or(255, |v| v.min(100)));
                out.push(s.case_bat.map_or(255, |v| v.min(100)));
                out.push(s.ear_flags);
            }
            Self::Error(code) => {
                out.push(0x8f);
                out.push(code as u8);
            }
        }
        out
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < 5 || buf[..3] != MAGIC {
            return None;
        }
        match buf[3] {
            0x81 if buf.len() == 10 && buf[4] <= 1 => Some(Self::Status {
                proxy_ready: buf[4] != 0,
                adapter_vid: u16::from_le_bytes([buf[5], buf[6]]),
                adapter_pid: u16::from_le_bytes([buf[7], buf[8]]),
                active_links: buf[9],
            }),
            0x82 if buf.len() == 18
                && buf[12] & !0x0f == 0
                && buf[13] <= 4
                && buf[14..17].iter().all(|&b| b == 255 || b <= 100)
                && buf[17] <= 3 =>
            {
                Some(Self::DeviceState(DeviceSnapshot {
                    bd_addr: read_addr(&buf[4..10]),
                    pid: u16::from_le_bytes([buf[10], buf[11]]),
                    flags: buf[12],
                    mode: Mode::decode(buf[13]),
                    left_bat: (buf[14] <= 100).then_some(buf[14]),
                    right_bat: (buf[15] <= 100).then_some(buf[15]),
                    case_bat: (buf[16] <= 100).then_some(buf[16]),
                    ear_flags: buf[17],
                }))
            }
            0x8f if buf.len() == 5 => Some(Self::Error(IpcError::decode(buf[4])?)),
            _ => None,
        }
    }
}

fn write_addr(out: &mut Vec<u8>, bd_addr: u64) {
    for i in 0..6 {
        out.push(((bd_addr >> (i * 8)) & 0xff) as u8);
    }
}

fn read_addr(bytes: &[u8]) -> u64 {
    let mut addr = 0u64;
    for (i, &b) in bytes.iter().take(6).enumerate() {
        addr |= u64::from(b) << (i * 8);
    }
    addr
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wire_roundtrip_all_messages() {
        let reqs = [
            Request::Ping,
            Request::Query {
                bd_addr: 0x0200_0000_0001,
                pid: 0x200a,
            },
            Request::SetMode {
                bd_addr: 0x0200_0000_0001,
                pid: 0x200a,
                mode: Mode::Cancel,
            },
            Request::Subscribe {
                bd_addr: 0x0200_0000_0001,
                pid: 0x2014,
            },
        ];
        for r in reqs {
            assert_eq!(Request::decode(&r.encode()), Some(r));
        }

        let rsps = [
            Response::Status {
                proxy_ready: true,
                adapter_vid: 0x8087,
                adapter_pid: 0x0033,
                active_links: 2,
            },
            Response::DeviceState(DeviceSnapshot {
                bd_addr: 0x0200_0000_0001,
                pid: 0x200a,
                flags: FLAG_CONNECTED | FLAG_ENCRYPTED | FLAG_AAP_OPEN,
                mode: Some(Mode::Transparent),
                left_bat: Some(82),
                right_bat: None,
                case_bat: Some(100),
                ear_flags: 1,
            }),
            Response::Error(IpcError::Timeout),
        ];
        for r in rsps {
            assert_eq!(Response::decode(&r.encode()), Some(r));
        }
    }
}
