//! Single-owner USB audio bridge with pluggable, bounded transports.
use crate::{
    ipc::{self, DeviceSnapshot, IpcError, Request, Response},
    l2cap::{HciL2capMux, MuxNotice},
    protocol::{supports_adaptive, supports_anc, Mode},
    usbip::{self, CmdSubmit, UsbDeviceDesc, UsbipCommand, USBIP_DIR_IN},
    voice::{Voice, VoiceIo, BAD, BUSY, INTERRUPTED, OVERFLOW, UNSUPPORTED},
    Result,
};
use alloc::{collections::VecDeque, vec::Vec};
const EP_CTRL: u32 = 0;
const EP_HCI_EVT: u32 = 1;
const EP_ACL: u32 = 2;

const MAX_QUEUE: usize = 64;
/// Select only these reader events when waiting. A full queue resumes on the
/// next host request; a still-signaled WinUSB read must not cause a hot loop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Interest {
    pub event: bool,
    pub acl: bool,
}
pub type Batch = (Vec<Vec<u8>>, Vec<MuxNotice>);
fn feed(requests: &mut VecDeque<CmdSubmit>, rx: &mut VecDeque<Vec<u8>>, out: &mut Vec<Vec<u8>>) {
    while let Some(data) = rx.front() {
        let Some(req) = requests.pop_front() else {
            break;
        };
        if data.len() > req.transfer_buffer_length as usize {
            out.push(req.fail(OVERFLOW));
        } else {
            out.push(req.reply(0, data.len() as u32, data, &[]));
            rx.pop_front();
        }
    }
}

/// Abstract USB HCI radio backend so protocol, USB/IP, and AAP flows are
/// deterministically testable without altering host drivers.
pub trait UsbHciTransport: VoiceIo {
    fn quiesce(&mut self) -> Result<()> {
        Ok(())
    }
    fn descriptor(&self) -> UsbDeviceDesc;
    fn control_transfer(
        &mut self,
        setup: [u8; 8],
        dir_in: bool,
        out_data: &[u8],
        max_in: usize,
    ) -> Result<Vec<u8>>;
    fn bulk_out_acl(&mut self, data: &[u8]) -> Result<()>;
    fn poll_hci_event(&mut self) -> Result<Option<Vec<u8>>>;
    fn poll_acl_in(&mut self) -> Result<Option<Vec<u8>>>;
}

pub struct ProxyCore<T: UsbHciTransport> {
    pub transport: T,
    pub mux: HciL2capMux,
    pub(crate) desc: UsbDeviceDesc,
    pending_evt_in: VecDeque<CmdSubmit>,
    pending_acl_in: VecDeque<CmdSubmit>,
    windows_rx: VecDeque<Vec<u8>>,
    events_rx: VecDeque<Vec<u8>>,
    voice: Voice,
    now: u64,
    failed_write: bool,
}

impl<T: UsbHciTransport> ProxyCore<T> {
    pub fn new(transport: T) -> Self {
        let desc = transport.descriptor();
        Self {
            transport,
            mux: HciL2capMux::new(),
            desc,
            pending_evt_in: VecDeque::new(),
            pending_acl_in: VecDeque::new(),
            windows_rx: VecDeque::new(),
            events_rx: VecDeque::new(),
            voice: Voice::default(),
            now: 0,
            failed_write: false,
        }
    }

    pub fn device_desc(&self) -> &UsbDeviceDesc {
        &self.desc
    }

    /// Clear a USB/IP attachment before restart. Drain native operations even
    /// when a previous cancellation failed. Old request numbers cannot survive.
    pub fn quiesce(&mut self) -> Result<()> {
        self.pending_evt_in.clear();
        self.pending_acl_in.clear();
        self.windows_rx.clear();
        self.events_rx.clear();
        self.mux = HciL2capMux::new();
        let stop = self.voice.select(&mut self.transport, 0, &mut Vec::new());
        let drain = self.transport.quiesce();
        stop.and(drain)
    }
    pub fn next_deadline(&self) -> Option<u64> {
        self.voice
            .deadline()
            .into_iter()
            .chain(self.mux.deadline())
            .min()
    }
    pub fn interest(&self) -> Interest {
        Interest {
            event: self.events_rx.len() < MAX_QUEUE,
            acl: self.windows_rx.len() < MAX_QUEUE,
        }
    }
    pub fn pending_count(&self) -> usize {
        self.pending_evt_in.len() + self.pending_acl_in.len() + self.voice.pending()
    }
    pub fn voice_active(&self) -> bool {
        self.voice.selected() != 0
    }
    fn in_use(&self, seq: u32) -> bool {
        self.pending_evt_in
            .iter()
            .chain(&self.pending_acl_in)
            .any(|s| s.seqnum == seq)
            || self.voice.has(seq)
    }
    fn control(&mut self, sub: &CmdSubmit, replies: &mut Vec<Vec<u8>>) -> Result<Vec<u8>> {
        let input = sub.direction == USBIP_DIR_IN;
        let s = sub.setup;
        if input != (s[0] & 0x80 != 0)
            || u16::from_le_bytes([s[6], s[7]]) as u32 != sub.transfer_buffer_length
            || sub.transfer_buffer_length > 4096
        {
            return Ok(sub.fail(BAD));
        }
        match s {
            // Classic HCI USB transport: interface 0 carries events and ACL,
            // interface 1 is the SCO alternate-setting interface.
            [1, 11, alt, 0, 1, 0, 0, 0] => {
                if alt != 0 {
                    self.mux.cancel_queued_orders();
                }
                return Ok(if self.voice.select(&mut self.transport, alt, replies)? {
                    sub.reply(0, 0, &[], &[])
                } else {
                    sub.fail(UNSUPPORTED)
                });
            }
            [0x81, 10, 0, 0, 1, 0, 1, 0] => {
                return Ok(sub.reply(0, 1, &[self.voice.selected()], &[]))
            }
            [1, 11, 0, 0, 0, 0, 0, 0] => return Ok(sub.reply(0, 0, &[], &[])),
            [1, 11, ..] => return Ok(sub.fail(BAD)),
            _ => {}
        }
        let data = self.transport.control_transfer(
            s,
            input,
            &sub.payload,
            sub.transfer_buffer_length as usize,
        )?;
        if data.len() > sub.transfer_buffer_length as usize {
            return Err("excess control response");
        }
        Ok(sub.reply(
            0,
            if input {
                data.len() as u32
            } else {
                sub.transfer_buffer_length
            },
            &data,
            &[],
        ))
    }

    /// Accept exactly one decoded command. A frame error is fatal to the
    /// attachment. An unsupported URB receives an explicit per-URB status.
    pub fn handle_usbip_command(&mut self, cmd: UsbipCommand) -> Result<Vec<Vec<u8>>> {
        let mut replies = Vec::new();
        match cmd {
            UsbipCommand::Unlink(u) => {
                if u.devid != self.desc.devid() || u.ep != 0 || self.in_use(u.seqnum) {
                    return Err("invalid unlink");
                }
                let found = self.in_use(u.unlink_seqnum);
                self.pending_evt_in.retain(|s| s.seqnum != u.unlink_seqnum);
                self.pending_acl_in.retain(|s| s.seqnum != u.unlink_seqnum);
                self.voice.unlink(&mut self.transport, u.unlink_seqnum)?;
                let status = if found { INTERRUPTED } else { 0 };
                replies.push(usbip::encode_ret_unlink(u.seqnum, status).to_vec());
            }
            UsbipCommand::Submit(sub) => {
                sub.validate()?;
                if sub.devid != self.desc.devid() || self.in_use(sub.seqnum) {
                    return Err("invalid or duplicate transfer");
                }
                let input = sub.direction == USBIP_DIR_IN;
                if !sub.iso.is_empty() {
                    if self.voice.full(sub.direction) {
                        self.voice
                            .poll(&mut self.transport, self.now, &mut replies)?;
                    }
                    if let Some(fail) = self.voice.submit(&mut self.transport, sub, self.now) {
                        replies.push(fail);
                    }
                } else if sub.ep == EP_CTRL {
                    let reply = self.control(&sub, &mut replies)?;
                    replies.push(reply);
                } else if sub.ep == EP_ACL && !input {
                    if sub.payload.len() > 4096 {
                        replies.push(sub.fail(BAD));
                    } else {
                        self.transport.bulk_out_acl(&sub.payload)?;
                        self.mux.on_windows_acl_tx(&sub.payload);
                        self.flush_injected_tx()?;
                        replies.push(sub.reply(0, sub.payload.len() as u32, &[], &[]));
                    }
                } else if input && matches!(sub.ep, EP_HCI_EVT | EP_ACL) {
                    let q = if sub.ep == EP_HCI_EVT {
                        &mut self.pending_evt_in
                    } else {
                        &mut self.pending_acl_in
                    };
                    if q.len() >= MAX_QUEUE {
                        replies.push(sub.fail(BUSY));
                    } else if sub.transfer_buffer_length == 0 {
                        replies.push(sub.fail(BAD));
                    } else {
                        q.push_back(sub);
                    }
                } else {
                    replies.push(sub.fail(UNSUPPORTED));
                }
            }
        }
        Ok(replies)
    }

    pub fn flush_injected_tx(&mut self) -> Result<()> {
        if !self.healthy() {
            return Err("accessory transport unavailable");
        }
        for pkt in self.mux.drain_tx() {
            if let Err(reason) = self.transport.bulk_out_acl(&pkt) {
                // The device may have consumed part of this write. Continuing
                // would leave our controller credits out of sync with Windows.
                self.failed_write = true;
                return Err(reason);
            }
        }
        Ok(())
    }

    pub(crate) fn healthy(&self) -> bool {
        !self.failed_write && self.mux.healthy()
    }
    pub fn pump_controller(&mut self) -> Result<Batch> {
        self.pump_at(self.now)
    }
    /// One bounded pass. The host waits on I/O, power and stop events between
    /// passes, using next_deadline() for the maximum wait, never a spin loop.
    pub(crate) fn update_clock(&mut self, now: u64) -> Result<()> {
        if now < self.now {
            return Err("nonmonotonic clock");
        }
        self.now = now;
        self.mux.advance(now);
        Ok(())
    }
    pub fn pump_at(&mut self, now: u64) -> Result<Batch> {
        self.update_clock(now)?;
        let mut replies = Vec::new();
        self.voice.poll(&mut self.transport, now, &mut replies)?;
        for _ in 0..MAX_QUEUE {
            if self.events_rx.len() >= MAX_QUEUE {
                break;
            }
            let Some(evt) = self.transport.poll_hci_event()? else {
                break;
            };
            if let Some(data) = self.mux.on_hci_event(&evt) {
                if let [0x05, 4, 0, lo, hi, _] = data.as_slice() {
                    let handle = u16::from_le_bytes([*lo, *hi]) & 0xfff;
                    self.windows_rx.retain(|p| {
                        p.len() < 2 || u16::from_le_bytes([p[0], p[1]]) & 0xfff != handle
                    });
                }
                if matches!(data.as_slice(), [0x0e, _, _, 3, 12, 0, ..]) {
                    self.windows_rx.clear();
                    self.voice.select(&mut self.transport, 0, &mut replies)?;
                }
                self.events_rx.push_back(data);
            }
        }
        feed(&mut self.pending_evt_in, &mut self.events_rx, &mut replies);
        self.flush_injected_tx()?;
        for _ in 0..MAX_QUEUE {
            if self.windows_rx.len() >= MAX_QUEUE {
                break;
            }
            let Some(acl) = self.transport.poll_acl_in()? else {
                break;
            };
            let continuation = acl.get(1).is_some_and(|b| b & 0x30 == 0x10);
            if let Some(data) = self.mux.route_owned(acl) {
                // Split only a reassembled signaling SDU. Never rewrite ordinary
                // media packets or continuation bytes that bypassed the mux.
                let mtu = self.mux.acl_mtu().max(27);
                if continuation
                    && data.len() > mtu + 4
                    && data.get(6..8) == Some(&[1, 0])
                    && data[1] & 0x30 == 0x20
                    && data.len() == 8 + usize::from(u16::from_le_bytes([data[4], data[5]]))
                {
                    if self.windows_rx.len() + (data.len() - 4).div_ceil(mtu) > MAX_QUEUE {
                        return Err("fragment batch too large");
                    }
                    for (i, payload) in data[4..].chunks(mtu).enumerate() {
                        let mut part = Vec::with_capacity(4 + payload.len());
                        part.extend([data[0], (data[1] & 0x0f) | if i == 0 { 0x20 } else { 0x10 }]);
                        part.extend((payload.len() as u16).to_le_bytes());
                        part.extend_from_slice(payload);
                        self.windows_rx.push_back(part);
                    }
                } else {
                    self.windows_rx.push_back(data);
                }
            }
        }
        feed(&mut self.pending_acl_in, &mut self.windows_rx, &mut replies);
        self.flush_injected_tx()?;
        Ok((replies, self.mux.drain_notices()))
    }

    pub fn snapshot(&self, bd_addr: u64, pid: u16) -> DeviceSnapshot {
        let link = self
            .mux
            .link_by_addr(bd_addr)
            .filter(|l| l.pid == Some(pid));
        let mut flags = 0u8;
        if let Some(l) = link {
            flags |= ipc::FLAG_CONNECTED;
            if l.encrypted {
                flags |= ipc::FLAG_ENCRYPTED;
            }
            if l.l2cap_state == crate::l2cap::ChannelState::Open {
                flags |= ipc::FLAG_AAP_OPEN;
            }
        }
        if supports_adaptive(pid) {
            flags |= ipc::FLAG_ADAPTIVE;
        }
        let aap = link
            .filter(|l| l.encrypted && l.l2cap_state == crate::l2cap::ChannelState::Open)
            .map(|l| &l.aap);
        let (left_bat, right_bat, case_bat) = if let Some(a) = aap {
            (
                a.battery
                    .left
                    .or(a.battery.single)
                    .filter(|c| !c.disconnected)
                    .map(|c| c.level),
                a.battery.right.filter(|c| !c.disconnected).map(|c| c.level),
                a.battery.case.filter(|c| !c.disconnected).map(|c| c.level),
            )
        } else {
            (None, None, None)
        };
        DeviceSnapshot {
            bd_addr,
            pid,
            flags,
            mode: aap.and_then(|a| a.mode),
            left_bat,
            right_bat,
            case_bat,
            ear_flags: aap.and_then(|a| a.ear).map_or(0, |e| {
                u8::from(e.primary == crate::protocol::EarState::InEar)
                    | (u8::from(e.secondary == crate::protocol::EarState::InEar) << 1)
            }),
        }
    }

    pub(crate) fn handle_ipc_request(&mut self, req: Request) -> Response {
        match req {
            Request::Ping => Response::Status {
                proxy_ready: true,
                adapter_vid: self.desc.id_vendor,
                adapter_pid: self.desc.id_product,
                active_links: self.mux.active_link_count().min(255) as u8,
            },
            Request::Query { bd_addr, pid } => {
                if self.mux.bound(bd_addr) != Some(pid) {
                    return Response::Error(IpcError::NotConnected);
                }
                Response::DeviceState(self.snapshot(bd_addr, pid))
            }
            Request::SetMode { bd_addr, pid, mode } => {
                if self.mux.bound(bd_addr) != Some(pid) || mode == Mode::Adaptive {
                    return Response::Error(IpcError::Rejected);
                }
                if self.voice_active() {
                    return Response::Error(IpcError::Busy);
                }
                if self.mux.set_mode(bd_addr, mode).is_err() || self.flush_injected_tx().is_err() {
                    return Response::Error(IpcError::NotReady);
                }
                Response::DeviceState(self.snapshot(bd_addr, pid))
            }
            Request::Subscribe { bd_addr, pid } => {
                if !supports_anc(pid) {
                    return Response::Error(IpcError::Unsupported);
                }
                self.mux.register_target(bd_addr, pid);
                if self.mux.bound(bd_addr) != Some(pid) || self.flush_injected_tx().is_err() {
                    return Response::Error(IpcError::NotReady);
                }
                Response::DeviceState(self.snapshot(bd_addr, pid))
            }
        }
    }
}

#[cfg(test)]
mod tests;
