//! Streaming USB/IP parser. The caller supplies bytes and waits on the
//! transport's events. No listener, name lookup, device discovery or busy loop.
use crate::{
    proxy::{ProxyCore, UsbHciTransport},
    usbip::{self, OpCommon, MAX_COMMAND, OP_REQ_DEVLIST, OP_REQ_IMPORT, USBIP_VERSION},
    Result,
};
use alloc::vec::Vec;
mod controls;
pub use controls::MenuId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Negotiating,
    Attached,
    Closed,
}
pub struct Session<T: UsbHciTransport> {
    core: ProxyCore<T>,
    state: State,
    single_import: bool,
    since: u64,
    now: u64,
    buf: Vec<u8>,
    partial: Option<u64>,
    close_result: Result<()>,
    menus: Vec<controls::Slot>,
}
impl<T: UsbHciTransport> Session<T> {
    pub fn new(io: T, now: u64) -> Self {
        let mut core = ProxyCore::new(io);
        core.mux.require_capacity();
        Self {
            core,
            state: State::Negotiating,
            single_import: false,
            since: now,
            now,
            buf: Vec::new(),
            partial: None,
            menus: Vec::new(),
            close_result: Ok(()),
        }
    }
    /// A service export is restricted to one previously admitted importer.
    /// A discovery request cannot reveal the adapter or its one-use bus ID.
    pub fn for_import(io: T, now: u64, bus: &str) -> Result<Self> {
        if bus.len() != 31 || !bus.bytes().all(|v| v.is_ascii_alphanumeric()) {
            return Err("invalid private export");
        }
        let mut session = Self::new(io, now);
        session.core.desc.busid.fill(0);
        session.core.desc.set_busid(bus);
        session.single_import = true;
        Ok(session)
    }
    pub fn state(&self) -> State {
        self.state
    }
    pub fn attached(&mut self) -> Option<&mut ProxyCore<T>> {
        (self.state == State::Attached).then_some(&mut self.core)
    }
    /// No idle polling is needed. A host should block on its I/O events, the
    /// supervisor heartbeat and this absolute deadline, whichever comes first.
    pub fn deadline(&self) -> Option<u64> {
        match self.state {
            State::Closed => None,
            State::Negotiating => Some(self.since.saturating_add(5000)),
            State::Attached => self
                .partial
                .into_iter()
                .chain(self.core.next_deadline())
                .chain(self.menus.iter().map(|p| p.menu.deadline()))
                .min(),
        }
    }
    pub fn close(&mut self) -> Result<()> {
        if self.state == State::Closed {
            return self.close_result;
        }
        self.menus.clear();
        self.buf.clear();
        self.partial = None;
        self.state = State::Closed;
        self.close_result = self.core.quiesce();
        self.close_result
    }
    /// Drain a caller-owned receive buffer, including a long post-stall backlog.
    /// Keep output bounded to a window, with a fresh monotonic timestamp per
    /// window. The sink must accept the replies in order or return an error.
    /// A failed sink is terminal: some operations may already have taken effect
    /// and retrying the input would be unsafe. Empty input polls completions.
    pub fn drain_input(
        &mut self,
        mut bytes: &[u8],
        mut clock: impl FnMut() -> u64,
        mut sink: impl FnMut(&[Vec<u8>]) -> Result<()>,
    ) -> Result<()> {
        // Independent of USB frame boundaries. A maximum-sized URB can
        // straddle several windows, handled by step's partial-message logic.
        const WINDOW: usize = 16 * 1024;
        loop {
            let (chunk, rest) = bytes.split_at(bytes.len().min(WINDOW));
            let replies = self.step(chunk, clock())?;
            if !replies.is_empty() {
                if let Err(reason) = sink(&replies) {
                    self.close()?;
                    return Err(reason);
                }
            }
            if rest.is_empty() {
                return Ok(());
            }
            bytes = rest;
        }
    }
    /// One bounded read (up to `MAX_COMMAND` bytes). For larger or variable
    /// buffers, use [Self::drain_input] to avoid accumulating all replies.
    /// Accept even the first URB immediately following an IMPORT in one read.
    /// At most one partial command is retained after returning.
    pub fn step(&mut self, input: &[u8], now: u64) -> Result<Vec<Vec<u8>>> {
        let result = self.step_inner(input, now);
        if result.is_err() {
            self.close()?;
        }
        result
    }
    fn step_inner(&mut self, input: &[u8], now: u64) -> Result<Vec<Vec<u8>>> {
        if self.state == State::Closed || now < self.now {
            return Err("invalid session time or state");
        }
        if (self.state == State::Negotiating && now.saturating_sub(self.since) >= 5000)
            || self.partial.is_some_and(|until| until <= now)
        {
            return Err("partial USB/IP message timed out");
        }
        self.now = now;
        self.expire_menus(now);
        if input.len() > MAX_COMMAND || self.buf.len() + input.len() > 2 * MAX_COMMAND {
            return Err("input batch too large");
        }
        self.buf.extend_from_slice(input);
        let mut replies = Vec::new();
        let mut used = 0;
        if self.state == State::Negotiating {
            let Some(op) = OpCommon::decode(&self.buf) else {
                return Ok(replies);
            };
            if op.version != USBIP_VERSION || op.status != 0 {
                return Err("unsupported USB/IP header");
            }
            let dev = self.core.device_desc();
            match op.code {
                OP_REQ_DEVLIST if !self.single_import => {
                    if self.buf.len() != 8 {
                        return Err("trailing data after list request");
                    }
                    replies.push(usbip::encode_devlist_reply(core::slice::from_ref(dev)));
                    self.close()?;
                    return Ok(replies);
                }
                OP_REQ_IMPORT if self.buf.len() < 40 => return Ok(replies),
                OP_REQ_IMPORT => {
                    if self.buf[8..40] != dev.busid || dev.busid_str().is_empty() {
                        replies.push(usbip::encode_import_reply(None));
                        self.close()?;
                        return Ok(replies);
                    }
                    replies.push(usbip::encode_import_reply(Some(dev)));
                    self.state = State::Attached;
                    used = 40;
                }
                _ => return Err("unsupported USB/IP operation"),
            }
        }
        self.core.update_clock(now)?;
        let mut commands = 0;
        while used < self.buf.len() {
            let Some((cmd, n)) = usbip::decode_command(&self.buf[used..])? else {
                break;
            };
            // MAX_COMMAND bounds the bytes and thus the command count.
            // Let USB completions progress during a coalesced backlog rather
            // than spending an entire queue on work that is already done.
            if commands == 32 {
                replies.extend(self.core.pump_at(now)?.0);
                commands = 0;
            }
            commands += 1;
            replies.extend(self.core.handle_usbip_command(cmd)?);
            used += n;
        }
        if used != 0 {
            self.buf.drain(..used);
            self.partial = None;
        }
        if self.buf.len() > MAX_COMMAND {
            return Err("retained command too large");
        }
        if !self.buf.is_empty() && self.partial.is_none() {
            self.partial = Some(now.saturating_add(2000));
        }
        replies.extend(self.core.pump_at(now)?.0);
        self.expire_menus(now);
        Ok(replies)
    }
}
impl<T: UsbHciTransport> Drop for Session<T> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
