//! Small, versioned control channel shared with the optional desktop client.
//! One physical link, ordered exchanges, at most one explicit change per menu.
//! The generation and revision prevent accidental replay, not authentication.
//! The host must separately authenticate its local pipe and resolve the
//! approved pair independently of any bytes supplied by the client.
use crate::{
    ipc::{self, DeviceSnapshot, IpcError, Request, Response},
    protocol::{supports_anc, Mode},
};
use alloc::vec::Vec;
const HEADER: usize = 24;
pub const MAX_MESSAGE: usize = HEADER + 18;
type Result<T> = core::result::Result<T, IpcError>;
const VALID: u8 = ipc::FLAG_CONNECTED | ipc::FLAG_ENCRYPTED;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pair {
    addr: u64,
    pid: u16,
}
impl Pair {
    pub fn new(addr: u64, pid: u16) -> Option<Self> {
        ((1..0xffff_ffff_ffff).contains(&addr) && supports_anc(pid)).then_some(Self { addr, pid })
    }
    fn query(self) -> Request {
        Request::Query {
            bd_addr: self.addr,
            pid: self.pid,
        }
    }
    fn subscribe(self) -> Request {
        Request::Subscribe {
            bd_addr: self.addr,
            pid: self.pid,
        }
    }
    fn choose(self, mode: Mode) -> Request {
        Request::SetMode {
            bd_addr: self.addr,
            pid: self.pid,
            mode,
        }
    }
    fn matches(self, s: &DeviceSnapshot) -> bool {
        self.addr == s.bd_addr
            && self.pid == s.pid
            && (s.flags & VALID) == VALID
            && (s.mode.is_none() || s.flags & ipc::FLAG_AAP_OPEN != 0)
    }
}

#[derive(Default, Clone, Copy, Eq, PartialEq)]
struct Tag {
    serial: u32,
    link: u64,
    revision: u64,
}
impl Tag {
    fn encode(self, body: &[u8]) -> Vec<u8> {
        let mut v = Vec::with_capacity(HEADER + body.len());
        v.extend(*b"TPA\x02");
        v.extend(self.serial.to_le_bytes());
        v.extend(self.link.to_le_bytes());
        v.extend(self.revision.to_le_bytes());
        v.extend_from_slice(body);
        v
    }
    fn read(v: &[u8]) -> Result<(Self, &[u8])> {
        if !(HEADER + 4..=MAX_MESSAGE).contains(&v.len()) || &v[..4] != b"TPA\x02" {
            return Err(IpcError::Rejected);
        }
        let tag = Self {
            serial: u32::from_le_bytes(v[4..8].try_into().unwrap()),
            link: u64::from_le_bytes(v[8..16].try_into().unwrap()),
            revision: u64::from_le_bytes(v[16..24].try_into().unwrap()),
        };
        Ok((tag, &v[HEADER..]))
    }
}

pub struct Client {
    pair: Pair,
    last: Tag,
    awaiting: bool,
    issuing: bool,
    current: Option<Mode>,
    wanted: Option<(Mode, u64)>,
}
impl Client {
    pub fn new(pair: Pair) -> Self {
        Self {
            pair,
            last: Tag::default(),
            awaiting: false,
            issuing: false,
            current: None,
            wanted: None,
        }
    }
    pub fn request(&mut self, choice: Option<Mode>) -> Result<Vec<u8>> {
        if self.awaiting {
            return Err(IpcError::Busy);
        }
        let request = if let Some(mode) = choice {
            if self.wanted.is_some()
                || self.current.is_none()
                || self.current == Some(mode)
                || mode == Mode::Adaptive
            {
                return Err(IpcError::Rejected);
            }
            self.wanted = Some((mode, self.last.revision));
            self.pair.choose(mode)
        } else if self.last.serial == 0 {
            self.pair.subscribe()
        } else {
            self.pair.query()
        };
        self.last.serial = self.last.serial.checked_add(1).ok_or(IpcError::Rejected)?;
        self.issuing = choice.is_some();
        self.awaiting = true;
        Ok(self.last.encode(&request.encode()))
    }
    pub fn reply(&mut self, buf: &[u8]) -> Result<Option<Mode>> {
        let (t, body) = Tag::read(buf)?;
        if !self.awaiting
            || t.serial != self.last.serial
            || t.link == 0
            || (self.last.link != 0 && self.last.link != t.link)
            || t.revision < self.last.revision
        {
            return Err(IpcError::Rejected);
        }
        let s = match Response::decode(body) {
            Some(Response::DeviceState(s)) if self.pair.matches(&s) => s,
            Some(Response::Error(e)) => return Err(e),
            _ => return Err(IpcError::Rejected),
        };
        // Only a subsequent read may confirm the choice. A write receipt
        // carries neither a new revision nor a fabricated current mode.
        if self.issuing && (t.revision != self.last.revision || s.mode.is_some()) {
            return Err(IpcError::Rejected);
        }
        if s.mode.is_some() && t.revision == 0 {
            return Err(IpcError::Rejected);
        }
        self.last = t;
        self.awaiting = false;
        self.current = s.mode;
        Ok(s.mode)
    }
    pub fn confirmed(&self) -> Option<Mode> {
        let (m, before) = self.wanted?;
        (!self.awaiting && self.last.revision > before && self.current == Some(m)).then_some(m)
    }
}

#[cfg(feature = "engine")]
mod engine {
    use super::*;
    use crate::proxy::{ProxyCore, UsbHciTransport};
    use alloc::rc::Rc;
    pub struct Menu {
        pair: Pair,
        tag: Tag,
        order: Option<Rc<()>>,
        closed: bool,
        until: u64,
        confirm_by: Option<u64>,
    }
    impl Menu {
        /// A host has to establish the caller's identity and allowed devices
        /// independently. Only an initial Subscribe can select from that list.
        /// The same first frame must still pass through call() to open the link.
        pub fn admit(first: &[u8], approved: &[Pair], now: u64) -> Result<Self> {
            let (tag, data) = Tag::read(first)?;
            if tag
                != (Tag {
                    serial: 1,
                    link: 0,
                    revision: 0,
                })
            {
                return Err(IpcError::Rejected);
            }
            let Some(Request::Subscribe { bd_addr, pid }) = Request::decode(data) else {
                return Err(IpcError::Rejected);
            };
            let pair = Pair::new(bd_addr, pid).ok_or(IpcError::Unsupported)?;
            if !approved.contains(&pair) {
                return Err(IpcError::Rejected);
            }
            Ok(Self::open(pair, now))
        }
        /// One instance per independently approved headset and pipe connection.
        /// Drop the menu with its USB session. It must never migrate between pumps.
        pub fn open(pair: Pair, now: u64) -> Self {
            Self {
                pair,
                tag: Tag::default(),
                order: None,
                closed: false,
                confirm_by: None,
                until: now.saturating_add(60_000),
            }
        }
        pub(crate) fn deadline(&self) -> u64 {
            self.confirm_by.map_or(self.until, |t| t.min(self.until))
        }
        pub(crate) fn connected<T: UsbHciTransport>(&self, core: &ProxyCore<T>) -> bool {
            !self.closed
                && core.mux.link_by_addr(self.pair.addr).is_some_and(|l| {
                    l.encrypted && l.generation == self.tag.link && l.pid == Some(self.pair.pid)
                })
        }
        pub fn call<T: UsbHciTransport>(
            &mut self,
            core: &mut ProxyCore<T>,
            now: u64,
            frame: &[u8],
        ) -> Result<Vec<u8>> {
            if self.closed {
                return Err(IpcError::Rejected);
            }
            let result = self.call_once(core, now, frame);
            if result.is_err() {
                self.closed = true;
                self.order = None;
            }
            result
        }
        fn call_once<T: UsbHciTransport>(
            &mut self,
            core: &mut ProxyCore<T>,
            now: u64,
            frame: &[u8],
        ) -> Result<Vec<u8>> {
            if now >= self.until || self.confirm_by.is_some_and(|t| now >= t) {
                return Err(IpcError::Timeout);
            }
            core.update_clock(now).map_err(|_| IpcError::Rejected)?;
            let (tag, data) = Tag::read(frame)?;
            if tag.serial != self.tag.serial.checked_add(1).ok_or(IpcError::Rejected)?
                || tag.link != self.tag.link
                || tag.revision != self.tag.revision
            {
                return Err(IpcError::Rejected);
            }
            let req = Request::decode(data).ok_or(IpcError::Rejected)?;
            let pair = self.pair;
            let link = core
                .mux
                .link_by_addr(pair.addr)
                .ok_or(IpcError::NotConnected)?;
            if !link.encrypted
                || (tag.link != 0 && tag.link != link.generation)
                || link.pid.is_some_and(|p| p != pair.pid)
            {
                return Err(IpcError::NotConnected);
            }
            if self.order.as_ref().is_some_and(|o| !link.owns(o)) {
                return Err(IpcError::Rejected);
            }
            if tag.serial == 1 {
                if req != pair.subscribe() {
                    return Err(IpcError::Rejected);
                }
                if core.voice_active() && link.l2cap_state != crate::l2cap::ChannelState::Open {
                    return Err(IpcError::Busy);
                }
            } else if let Request::SetMode { mode, .. } = req {
                if self.order.is_some()
                    || mode == Mode::Adaptive
                    || req != pair.choose(mode)
                    || link.mode_revision != tag.revision
                    || link.aap.mode.is_none()
                    || link.aap.mode == Some(mode)
                {
                    return Err(IpcError::Rejected);
                }
                if core.voice_active() || link.aap.pending_mode.is_some() {
                    return Err(IpcError::Busy);
                }
                self.order = Some(Rc::new(()));
                self.confirm_by = Some(now.saturating_add(3000));
            } else if req != pair.query() {
                return Err(IpcError::Rejected);
            }
            let mut response = core.handle_ipc_request(req);
            if matches!(req, Request::SetMode { .. })
                && matches!(response, Response::DeviceState(_))
            {
                core.mux
                    .bind_order(pair.addr, self.order.as_ref().ok_or(IpcError::Rejected)?);
            }
            let link = core
                .mux
                .link_by_addr(pair.addr)
                .ok_or(IpcError::NotConnected)?;
            match &mut response {
                Response::DeviceState(s) if pair.matches(s) => {
                    if link.aap.pending_mode.is_some() {
                        s.mode = None;
                    } else if s.mode.is_some() {
                        self.confirm_by = None;
                    }
                }
                Response::Error(e) => return Err(*e),
                _ => return Err(IpcError::Rejected),
            }
            self.tag = Tag {
                serial: tag.serial,
                link: link.generation,
                revision: link.mode_revision,
            };
            Ok(self.tag.encode(&response.encode()))
        }
    }
}
#[cfg(feature = "engine")]
pub use engine::Menu;
