//! Bluetooth Classic HCI ACL + L2CAP Signaling & AAP channel multiplexer.
//!
//! Sits transparently between the Windows Bluetooth host stack (`bthport.sys`)
//! and the physical USB HCI controller:
//! 1. Tracks active BR/EDR ACL handles (`Connection Complete`), encryption
//!    state (`Encryption Change`), and disconnects (`Disconnection Complete`).
//! 2. Tracks Windows-allocated L2CAP CIDs on `CID 0x0001` so synthetic channels
//!    allocated from `0x7FFE` downward avoid known Windows CIDs.
//! 3. Opens a private L2CAP channel on `PSM 0x1001` (Apple AAP) directly over
//!    the encrypted ACL handle, drives L2CAP signaling + AAP handshake, and
//!    strips all private signaling/data packets from Windows' RX path.
//! 4. Accounts for injected ACL packets in `HCI_Number_Of_Completed_Packets`
//!    (`Event 0x13`) so Windows' HCI credit counter remains exact.

use crate::protocol::{self, AapEvent, AapState, Mode, HELLO, PSM_AAP, SUBSCRIBE};
use alloc::collections::{BTreeMap, VecDeque};
use alloc::{
    rc::{Rc, Weak},
    vec::Vec,
};

const CID_SIGNALING: u16 = 0x0001;

const L2CAP_COMMAND_REJECT: u8 = 0x01;
const L2CAP_CONNECTION_REQ: u8 = 0x02;
const L2CAP_CONNECTION_RSP: u8 = 0x03;
const L2CAP_CONFIG_REQ: u8 = 0x04;
const L2CAP_CONFIG_RSP: u8 = 0x05;
const L2CAP_DISCONNECTION_REQ: u8 = 0x06;
const L2CAP_DISCONNECTION_RSP: u8 = 0x07;

const HCI_EVT_CONN_COMPLETE: u8 = 0x03;
const HCI_EVT_DISCONN_COMPLETE: u8 = 0x05;
const HCI_EVT_ENCRYPTION_CHANGE: u8 = 0x08;
const HCI_EVT_COMMAND_COMPLETE: u8 = 0x0e;
const HCI_EVT_NUM_COMPLETED_PACKETS: u8 = 0x13;

const HCI_OP_RESET: u16 = 0x0c03;
const HCI_OP_READ_BUFFER_SIZE: u16 = 0x1005;

const MAX_PENDING: usize = 64;
const MAX_TARGETS: usize = 16;

const DEFAULT_ACL_MTU: usize = 1021;
const SYNTHETIC_MTU: u16 = 672;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelState {
    Idle,
    WaitConnRsp,
    Configuring { local_done: bool, remote_done: bool },
    Open,
    Disconnecting,
}

#[derive(Clone, Debug)]
struct Reassembly {
    cid: u16,
    expected_len: usize,
    buf: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct LinkSession {
    pub handle: u16,
    pub bd_addr: u64,
    pub encrypted: bool,
    pub pid: Option<u16>,
    pub l2cap_state: ChannelState,
    pub local_cid: u16,
    pub remote_cid: u16,
    pub conn_sig_id: u8,
    pub cfg_sig_id: u8,
    pub disc_sig_id: u8,
    pub injected_pending: u16,
    // One counter per outstanding private packet; no allocation per A2DP packet.
    preceding_host: VecDeque<u32>,
    host_tail: u32,
    tx_remaining: usize,
    pub generation: u64,
    pub mode_revision: u64,
    pub mode_sent: bool,
    owner: Option<Weak<()>>,
    pub mode_deadline: Option<u64>,
    signal_deadline: Option<u64>,
    pub aap: AapState,
    rx_reasm: Option<Reassembly>,
    tx_reasm: Option<Reassembly>,
    used_cids: Vec<u16>,
    // Never claim a Windows signal ID, even on wrap-around. Only 32 B/link.
    windows_ids: [u64; 4],
    conflict: bool,
}

impl LinkSession {
    fn new(handle: u16, bd_addr: u64) -> Self {
        Self {
            handle,
            bd_addr,
            encrypted: false,
            pid: None,
            l2cap_state: ChannelState::Idle,
            local_cid: 0,
            remote_cid: 0,
            conn_sig_id: 0,
            cfg_sig_id: 0,
            disc_sig_id: 0,
            injected_pending: 0,
            preceding_host: VecDeque::new(),
            host_tail: 0,
            tx_remaining: 0,
            generation: 0,
            mode_revision: 0,
            mode_sent: false,
            owner: None,
            mode_deadline: None,
            signal_deadline: None,
            aap: AapState::default(),
            rx_reasm: None,
            tx_reasm: None,
            used_cids: Vec::new(),
            windows_ids: [0; 4],
            conflict: false,
        }
    }

    pub(crate) fn owns(&self, owner: &Rc<()>) -> bool {
        self.owner
            .as_ref()
            .is_some_and(|p| p.ptr_eq(&Rc::downgrade(owner)))
    }
    fn withdraw(&mut self) {
        self.owner = None;
        self.mode_sent = false;
        self.aap.pending_mode = None;
        self.mode_deadline = None;
    }
    fn mark_private(&mut self) {
        self.preceding_host
            .push_back(core::mem::take(&mut self.host_tail));
        self.injected_pending += 1;
    }
    fn forward_completions(&mut self, count: u16) -> u16 {
        let mut n = u32::from(count);
        let mut host = count;
        // Completion order is FIFO per connection, not "all private first".
        while n > 0 {
            let Some(before) = self.preceding_host.front_mut() else {
                self.host_tail = self.host_tail.saturating_sub(n);
                break;
            };
            let ordinary = n.min(*before);
            *before -= ordinary;
            n -= ordinary;
            if n == 0 {
                break;
            }
            self.preceding_host.pop_front();
            self.injected_pending -= 1;
            host -= 1;
            n -= 1;
        }
        host
    }

    fn windows_id(&self, id: u8) -> bool {
        self.windows_ids[usize::from(id) / 64] & (1u64 << (id & 63)) != 0
    }
    fn note_windows_cid(&mut self, cid: u16) {
        if (0x7f00..=0x7ffe).contains(&cid) && !self.used_cids.contains(&cid) {
            self.used_cids.push(cid);
        }
    }

    fn alloc_local_cid(&self) -> Option<u16> {
        (0x7f00u16..=0x7ffeu16)
            .rev()
            .find(|cid| !self.used_cids.contains(cid))
    }

    fn reset_aap_channel(&mut self) {
        self.l2cap_state = ChannelState::Idle;
        self.local_cid = 0;
        self.remote_cid = 0;
        self.conn_sig_id = 0;
        self.cfg_sig_id = 0;
        self.disc_sig_id = 0;
        self.aap.reset();
        self.rx_reasm = None;
        self.mode_sent = false;
        self.owner = None;
        self.mode_deadline = None;
        self.signal_deadline = None;
        self.mode_revision = 0;
        self.generation = next_generation();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MuxNotice {
    LinkConnected { handle: u16, bd_addr: u64 },
    LinkEncrypted { handle: u16, bd_addr: u64 },
    LinkDisconnected { handle: u16, bd_addr: u64 },
    AapReady { bd_addr: u64, pid: u16 },
    AapEvent { bd_addr: u64, event: AapEvent },
    AapClosed { bd_addr: u64 },
}

/// Process-local freshness token. A menu cannot outlive either a channel reset
/// or a complete USB reattachment, even when the host reuses the same handle.
fn next_generation() -> u64 {
    use core::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(1);
    SEQUENCE.fetch_add(1, Ordering::Relaxed)
}

pub struct HciL2capMux {
    links: BTreeMap<u16, LinkSession>,
    targets: BTreeMap<u64, u16>,
    tx_queue: Vec<Vec<u8>>,
    notices: Vec<MuxNotice>,
    acl_mtu: usize,
    next_sig_id: u8,
    // None is the pre-descriptor simulation limit. A real controller's
    // Read Buffer Size reserves a slot before any accessory traffic.
    capacity: Option<usize>,
    now: u64,
    failed: bool,
}

impl Default for HciL2capMux {
    fn default() -> Self {
        Self::new()
    }
}

impl HciL2capMux {
    pub fn new() -> Self {
        Self {
            links: BTreeMap::new(),
            targets: BTreeMap::new(),
            tx_queue: Vec::new(),
            notices: Vec::new(),
            acl_mtu: DEFAULT_ACL_MTU,
            next_sig_id: 0x90,
            capacity: None,
            now: 0,
            failed: false,
        }
    }

    pub fn acl_mtu(&self) -> usize {
        self.acl_mtu
    }

    pub fn advance(&mut self, now: u64) {
        self.now = now;
        for link in self.links.values_mut() {
            if link.signal_deadline.is_some_and(|t| t <= now) {
                let h = link.handle;
                self.tx_queue.retain(|x| !for_handle(x, h));
                link.reset_aap_channel();
                self.notices.push(MuxNotice::AapClosed {
                    bd_addr: link.bd_addr,
                });
            }
            if link.mode_deadline.is_some_and(|t| t <= now) {
                link.withdraw();
                link.aap.mode = None;
                let h = link.handle;
                self.tx_queue.retain(|x| !is_mode_for(x, h));
            }
        }
    }
    pub fn deadline(&self) -> Option<u64> {
        self.links
            .values()
            .flat_map(|l| [l.mode_deadline, l.signal_deadline])
            .flatten()
            .min()
    }
    pub fn healthy(&self) -> bool {
        !self.failed
    }
    pub fn require_capacity(&mut self) {
        self.capacity = Some(0);
    }
    pub fn bound(&self, addr: u64) -> Option<u16> {
        self.targets.get(&addr).copied()
    }

    /// Registers an Apple Bluetooth MAC + Product ID as eligible for AAP multiplexing.
    pub fn register_target(&mut self, bd_addr: u64, pid: u16) {
        if !protocol::supports_anc(pid)
            || !(1..0xffff_ffff_ffff).contains(&bd_addr)
            || self.bound(bd_addr).is_some_and(|p| p != pid)
            || (!self.targets.contains_key(&bd_addr) && self.targets.len() >= MAX_TARGETS)
        {
            return;
        }
        self.targets.insert(bd_addr, pid);
        let handle_to_open = self
            .links
            .values_mut()
            .find(|l| l.bd_addr == bd_addr)
            .map(|l| {
                l.pid = Some(pid);
                l.aap.pid = pid;
                (l.handle, l.encrypted && l.l2cap_state == ChannelState::Idle)
            });
        if let Some((handle, true)) = handle_to_open {
            self.open_aap_channel(handle);
        }
    }

    pub fn link_by_addr(&self, bd_addr: u64) -> Option<&LinkSession> {
        let mut matches = self.links.values().filter(|l| l.bd_addr == bd_addr);
        let link = matches.next()?;
        (matches.next().is_none() && !link.conflict).then_some(link)
    }

    pub fn active_link_count(&self) -> usize {
        self.links.len()
    }

    pub(crate) fn bind_order(&mut self, addr: u64, owner: &Rc<()>) {
        if let Some(l) = self.links.values_mut().find(|l| l.bd_addr == addr) {
            l.owner = Some(Rc::downgrade(owner));
        }
    }
    /// A voice call takes priority over any UI operation still awaiting credit.
    pub(crate) fn cancel_queued_orders(&mut self) {
        for l in self.links.values_mut() {
            if l.aap.pending_mode.is_some() && !l.mode_sent {
                l.withdraw();
                self.tx_queue.retain(|p| !is_mode_for(p, l.handle));
            }
        }
    }

    pub fn drain_tx(&mut self) -> Vec<Vec<u8>> {
        if self.tx_queue.is_empty() || self.failed {
            return Vec::new();
        }
        let active: usize = self
            .links
            .values()
            .map(|l| usize::from(l.injected_pending))
            .sum();
        let mut budget = self.capacity.unwrap_or(MAX_PENDING).saturating_sub(active);
        let mut sent = Vec::new();
        for packet in core::mem::take(&mut self.tx_queue) {
            let Some((h, _, _)) = parse_acl(&packet) else {
                continue;
            };
            let Some(link) = self.links.get_mut(&h) else {
                continue;
            };
            if !link.encrypted {
                continue;
            }
            if is_mode_for(&packet, h) && link.owner.as_ref().is_some_and(|o| o.strong_count() == 0)
            {
                link.withdraw();
                continue;
            }
            if budget == 0 || link.tx_remaining != 0 {
                self.tx_queue.push(packet);
                continue;
            }
            if is_mode_for(&packet, h) {
                if link.aap.pending_mode.is_none() {
                    continue;
                }
                link.mode_sent = true;
            }
            link.mark_private();
            budget -= 1;
            sent.push(packet);
        }
        sent
    }

    pub fn drain_notices(&mut self) -> Vec<MuxNotice> {
        core::mem::take(&mut self.notices)
    }

    fn alloc_sig_id(&mut self, handle: u16) -> Option<u8> {
        let link = self.links.get(&handle)?;
        for _ in 0..u8::MAX {
            let id = self.next_sig_id;
            self.next_sig_id = id.wrapping_add(1).max(1);
            if !link.windows_id(id)
                && id != link.conn_sig_id
                && id != link.cfg_sig_id
                && id != link.disc_sig_id
            {
                return Some(id);
            }
        }
        None
    }

    fn queue_l2cap_sdu(&mut self, handle: u16, cid: u16, sdu: &[u8]) {
        let mut full = Vec::with_capacity(4 + sdu.len());
        full.extend_from_slice(&(sdu.len() as u16).to_le_bytes());
        full.extend_from_slice(&cid.to_le_bytes());
        full.extend_from_slice(sdu);

        let mtu = self.acl_mtu.max(27);
        let mut offset = 0usize;
        let mut first = true;
        while offset < full.len() {
            let chunk_len = (full.len() - offset).min(mtu);
            // PB = 0b10 (start of L2CAP PDU) or 0b01 (continuation).
            let pb: u16 = if first { 0b10 } else { 0b01 };
            let hdr = (handle & 0x0fff) | (pb << 12);
            let mut pkt = Vec::with_capacity(4 + chunk_len);
            pkt.extend_from_slice(&hdr.to_le_bytes());
            pkt.extend_from_slice(&(chunk_len as u16).to_le_bytes());
            pkt.extend_from_slice(&full[offset..offset + chunk_len]);
            if self.tx_queue.len() >= MAX_PENDING {
                self.failed = true;
                return;
            }
            self.tx_queue.push(pkt);
            offset += chunk_len;
            first = false;
        }
    }

    fn queue_signaling(&mut self, handle: u16, code: u8, id: u8, data: &[u8]) {
        let mut sdu = Vec::with_capacity(4 + data.len());
        sdu.push(code);
        sdu.push(id);
        sdu.extend_from_slice(&(data.len() as u16).to_le_bytes());
        sdu.extend_from_slice(data);
        self.queue_l2cap_sdu(handle, CID_SIGNALING, &sdu);
    }

    pub fn open_aap_channel(&mut self, handle: u16) -> bool {
        let Some(link) = self.links.get(&handle) else {
            return false;
        };
        if link.conflict
            || !link.encrypted
            || link.pid.is_none()
            || link.l2cap_state != ChannelState::Idle
        {
            return false;
        }
        let Some(scid) = link.alloc_local_cid() else {
            return false;
        };
        let Some(sig_id) = self.alloc_sig_id(handle) else {
            return false;
        };
        if let Some(link) = self.links.get_mut(&handle) {
            link.local_cid = scid;
            link.remote_cid = 0;
            link.signal_deadline = Some(self.now.saturating_add(5000));
            link.conn_sig_id = sig_id;
            link.l2cap_state = ChannelState::WaitConnRsp;
        }
        let mut req = [0u8; 4];
        req[0..2].copy_from_slice(&PSM_AAP.to_le_bytes());
        req[2..4].copy_from_slice(&scid.to_le_bytes());
        self.queue_signaling(handle, L2CAP_CONNECTION_REQ, sig_id, &req);
        true
    }

    pub fn set_mode(&mut self, bd_addr: u64, mode: Mode) -> Result<(), &'static str> {
        let (handle, remote_cid, can_set) = {
            let link = self.link_by_addr(bd_addr).ok_or("device not connected")?;
            if !link.encrypted
                || link.l2cap_state != ChannelState::Open
                || !link.aap.subscribed
                || link.aap.mode.is_none()
                || link.aap.pending_mode.is_some()
            {
                return Err("aap channel not ready");
            }
            (link.handle, link.remote_cid, link.aap.can_set(mode))
        };
        if !can_set {
            return Err("mode unsupported for model");
        }
        if let Some(link) = self.links.get_mut(&handle) {
            link.owner = None;
            link.aap.pending_mode = Some(mode);
            link.mode_deadline = Some(self.now.saturating_add(3000));
            link.mode_sent = false;
        }
        self.queue_l2cap_sdu(handle, remote_cid, &mode.set_packet());
        Ok(())
    }

    pub fn close_aap_channel(&mut self, bd_addr: u64) {
        let info = self
            .links
            .values()
            .find(|l| l.bd_addr == bd_addr)
            .and_then(|l| {
                (l.l2cap_state == ChannelState::Open).then_some((
                    l.handle,
                    l.remote_cid,
                    l.local_cid,
                ))
            });
        if let Some((handle, dcid, scid)) = info {
            let Some(sig_id) = self.alloc_sig_id(handle) else {
                return;
            };
            self.tx_queue.retain(|p| !for_handle(p, handle));
            if let Some(link) = self.links.get_mut(&handle) {
                link.aap.pending_mode = None;
                link.mode_deadline = None;
                link.signal_deadline = Some(self.now.saturating_add(5000));
                link.disc_sig_id = sig_id;
                link.l2cap_state = ChannelState::Disconnecting;
            }
            let mut body = [0u8; 4];
            body[0..2].copy_from_slice(&dcid.to_le_bytes());
            body[2..4].copy_from_slice(&scid.to_le_bytes());
            self.queue_signaling(handle, L2CAP_DISCONNECTION_REQ, sig_id, &body);
        }
    }

    /// Processes an HCI Event packet from the Bluetooth controller (`EP 0x81`).
    /// Returns `Some(filtered_event)` to forward to Windows, or `None` to swallow it.
    pub fn on_hci_event(&mut self, pkt: &[u8]) -> Option<Vec<u8>> {
        if pkt.len() < 2 {
            return Some(pkt.to_vec());
        }
        let evt = pkt[0];
        let param_len = usize::from(pkt[1]);
        if pkt.len() != 2 + param_len {
            return Some(pkt.to_vec());
        }
        let params = &pkt[2..2 + param_len];
        match evt {
            HCI_EVT_CONN_COMPLETE if params.len() >= 11 => {
                let status = params[0];
                let handle = u16::from_le_bytes([params[1], params[2]]) & 0x0fff;
                let bd_addr = le_bd_addr(&params[3..9]);
                let link_type = params[9];
                if status == 0 && link_type == 0x01 {
                    self.tx_queue.retain(|p| !for_handle(p, handle));
                    let mut session = LinkSession::new(handle, bd_addr);
                    session.generation = next_generation();
                    session.encrypted = params[10] != 0;
                    // Reused addresses with two live handles cannot be pinned
                    // to an endpoint. Keep ordinary host traffic on both.
                    for other in self
                        .links
                        .values_mut()
                        .filter(|l| l.bd_addr == bd_addr && l.handle != handle)
                    {
                        session.conflict = true;
                        other.conflict = true;
                        self.tx_queue.retain(|p| !for_handle(p, other.handle));
                        other.reset_aap_channel();
                    }
                    if let Some(&pid) = self.targets.get(&bd_addr) {
                        session.pid = Some(pid);
                        session.aap.pid = pid;
                    }
                    self.links.insert(handle, session);
                    self.notices
                        .push(MuxNotice::LinkConnected { handle, bd_addr });
                }
            }
            HCI_EVT_DISCONN_COMPLETE if params.len() >= 4 => {
                let status = params[0];
                let handle = u16::from_le_bytes([params[1], params[2]]) & 0x0fff;
                if status == 0 {
                    self.tx_queue.retain(|p| !for_handle(p, handle));
                    if let Some(removed) = self.links.remove(&handle) {
                        if removed.l2cap_state != ChannelState::Idle {
                            self.notices.push(MuxNotice::AapClosed {
                                bd_addr: removed.bd_addr,
                            });
                        }
                        self.notices.push(MuxNotice::LinkDisconnected {
                            handle,
                            bd_addr: removed.bd_addr,
                        });
                    }
                }
            }
            HCI_EVT_ENCRYPTION_CHANGE | 0x59 if params.len() >= 4 => {
                let status = params[0];
                let handle = u16::from_le_bytes([params[1], params[2]]) & 0x0fff;
                let enabled = params[3] != 0;
                if status != 0 || !enabled {
                    self.tx_queue.retain(|p| !for_handle(p, handle));
                    if let Some(link) = self.links.get_mut(&handle) {
                        link.encrypted = false;
                        link.reset_aap_channel();
                        self.notices.push(MuxNotice::AapClosed {
                            bd_addr: link.bd_addr,
                        });
                    }
                } else {
                    let open_info = if let Some(link) = self.links.get_mut(&handle) {
                        link.encrypted = enabled;
                        let bd_addr = link.bd_addr;
                        if enabled {
                            self.notices
                                .push(MuxNotice::LinkEncrypted { handle, bd_addr });
                        }
                        enabled && link.pid.is_some() && link.l2cap_state == ChannelState::Idle
                    } else {
                        false
                    };
                    if open_info {
                        self.open_aap_channel(handle);
                    }
                }
            }
            HCI_EVT_COMMAND_COMPLETE if params.len() >= 3 => {
                let opcode = u16::from_le_bytes([params[1], params[2]]);
                if opcode == HCI_OP_RESET && params.get(3) == Some(&0) {
                    self.links.clear();
                    self.targets.clear();
                    self.notices.clear();
                    self.capacity = self.capacity.map(|_| 0);
                    self.acl_mtu = DEFAULT_ACL_MTU;
                    self.tx_queue.clear();
                } else if opcode == HCI_OP_READ_BUFFER_SIZE && params.len() >= 7 && params[3] == 0 {
                    let acl_len = u16::from_le_bytes([params[4], params[5]]) as usize;
                    if acl_len >= 27 {
                        self.acl_mtu = acl_len;
                        if params.len() >= 11 {
                            let count = u16::from_le_bytes([params[7], params[8]]);
                            self.capacity = Some(usize::from(count > 1));
                            if count > 1 {
                                // Do not lend a controller slot to both hosts.
                                let mut reply = pkt.to_vec();
                                reply[9..11].copy_from_slice(&(count - 1).to_le_bytes());
                                return Some(reply);
                            }
                        }
                    }
                }
            }
            HCI_EVT_NUM_COMPLETED_PACKETS
                if !params.is_empty()
                    && params[0] > 0
                    && params.len() == 1 + usize::from(params[0]) * 4 =>
            {
                return self.filter_completed_packets(params);
            }
            _ => {}
        }
        Some(pkt.to_vec())
    }

    fn filter_completed_packets(&mut self, params: &[u8]) -> Option<Vec<u8>> {
        let count = usize::from(params[0]);
        if params.len() < 1 + count * 4 {
            return None;
        }
        let mut entries: Vec<(u16, u16)> = Vec::with_capacity(count);
        for i in 0..count {
            // Event 0x13 is an array of (handle, completed) pairs.
            let h_off = 1 + i * 4;
            let c_off = h_off + 2;
            let handle = u16::from_le_bytes([params[h_off], params[h_off + 1]]) & 0x0fff;
            let completed = u16::from_le_bytes([params[c_off], params[c_off + 1]]);
            let remaining = if let Some(link) = self.links.get_mut(&handle) {
                link.forward_completions(completed)
            } else {
                completed
            };
            if remaining > 0 {
                entries.push((handle, remaining));
            }
        }
        if entries.is_empty() {
            return None;
        }
        let mut out = Vec::with_capacity(3 + entries.len() * 4);
        out.push(HCI_EVT_NUM_COMPLETED_PACKETS);
        out.push((1 + entries.len() * 4) as u8);
        out.push(entries.len() as u8);
        for &(h, c) in &entries {
            out.extend_from_slice(&h.to_le_bytes());
            out.extend_from_slice(&c.to_le_bytes());
        }
        Some(out)
    }

    /// Inspects an outbound HCI ACL packet from Windows (`EP 0x02`) to learn
    /// Windows-allocated L2CAP CIDs. Always forwards Windows TX packets unchanged.
    pub fn on_windows_acl_tx(&mut self, pkt: &[u8]) {
        let Some((handle, pb, payload)) = parse_acl(pkt) else {
            return;
        };
        let Some(link) = self.links.get_mut(&handle) else {
            return;
        };
        link.host_tail = link.host_tail.saturating_add(1);
        if pb != 1 {
            link.tx_reasm = None;
            link.tx_remaining = 0;
            if payload.len() < 4 {
                return;
            }
            let full = 4 + usize::from(u16::from_le_bytes([payload[0], payload[1]]));
            link.tx_remaining = full.saturating_sub(payload.len());
            // Never copy or reassemble ordinary outgoing audio.
            if u16::from_le_bytes([payload[2], payload[3]]) != CID_SIGNALING {
                return;
            }
        } else {
            link.tx_remaining = link.tx_remaining.saturating_sub(payload.len());
            if link.tx_reasm.is_none() {
                return;
            }
        }
        if let Some((CID_SIGNALING, sdu)) = feed_reasm(&mut link.tx_reasm, pb, payload) {
            self.sniff_windows_signaling_tx(handle, &sdu);
        }
    }

    fn sniff_windows_signaling_tx(&mut self, handle: u16, sdu: &[u8]) {
        let mut off = 0usize;
        while off + 4 <= sdu.len() {
            let code = sdu[off];
            let len = u16::from_le_bytes([sdu[off + 2], sdu[off + 3]]) as usize;
            if off + 4 + len > sdu.len() {
                break;
            }
            let data = &sdu[off + 4..off + 4 + len];
            if let Some(link) = self.links.get_mut(&handle) {
                let id = sdu[off + 1];
                // Responses echo a peer's ID. Only local requests reserve one.
                if id != 0
                    && matches!(
                        code,
                        2 | 4 | 6 | 8 | 10 | 12 | 14 | 16 | 18 | 20 | 22 | 23 | 25
                    )
                {
                    link.windows_ids[usize::from(id) / 64] |= 1u64 << (id & 63);
                }
                let local = match (code, data) {
                    (L2CAP_CONNECTION_REQ, [_, _, lo, hi, ..]) => {
                        Some(u16::from_le_bytes([*lo, *hi]))
                    }
                    (L2CAP_CONNECTION_RSP, [lo, hi, _, _, _, _, _, _, ..]) => {
                        Some(u16::from_le_bytes([*lo, *hi]))
                    }
                    (L2CAP_DISCONNECTION_REQ, [_, _, lo, hi, ..]) => {
                        Some(u16::from_le_bytes([*lo, *hi]))
                    }
                    _ => None,
                };
                if let Some(cid) = local {
                    link.note_windows_cid(cid);
                    if cid != 0 && cid == link.local_cid {
                        // Prefer the native channel. Do not consume even its
                        // first data packet, or try another CID on this link.
                        link.conflict = true;
                        self.tx_queue.retain(|p| !for_handle(p, handle));
                        link.reset_aap_channel();
                        self.notices.push(MuxNotice::AapClosed {
                            bd_addr: link.bd_addr,
                        });
                    }
                }
            }
            off += 4 + len;
        }
    }

    /// Processes an inbound HCI ACL packet from the controller (`EP 0x82`).
    /// Returns `Some(pkt)` for Windows `bthport.sys`, or `None` if consumed by AAP.
    pub fn on_controller_acl_rx(&mut self, pkt: &[u8]) -> Option<Vec<u8>> {
        self.route_owned(pkt.to_vec())
    }
    /// Forward the original allocation on the hot path. When we have not
    /// opened a channel, even fragmented signaling belongs entirely to Windows.
    pub(crate) fn route_owned(&mut self, pkt: Vec<u8>) -> Option<Vec<u8>> {
        let Some((handle, pb, payload)) = parse_acl(&pkt) else {
            return Some(pkt);
        };
        let Some(link) = self.links.get_mut(&handle) else {
            return Some(pkt);
        };
        if link.local_cid == 0 {
            return Some(pkt);
        }
        if pb != 1 {
            link.rx_reasm = None;
            if payload.len() < 4 {
                return Some(pkt);
            }
            let cid = u16::from_le_bytes([payload[2], payload[3]]);
            if cid != CID_SIGNALING && cid != link.local_cid {
                return Some(pkt);
            }
            let requested = usize::from(u16::from_le_bytes([payload[0], payload[1]]));
            if requested > 4096 || requested < payload.len() - 4 {
                // Do not treat a malformed prefix as a valid Apple report.
                return (cid == CID_SIGNALING).then_some(pkt);
            }
        } else {
            let Some(slot) = link.rx_reasm.as_ref() else {
                return Some(pkt);
            };
            if payload.len() > slot.expected_len - slot.buf.len() {
                link.rx_reasm = None;
                return None;
            }
        }
        let our_cid = link.local_cid;
        let finished = feed_reasm(&mut link.rx_reasm, pb, payload);
        let (cid, sdu) = finished?;

        if our_cid != 0 && cid == our_cid {
            self.handle_aap_sdu(handle, &sdu);
            return None;
        }

        if cid == CID_SIGNALING {
            let filtered = self.filter_rx_signaling(handle, &sdu);
            if filtered.is_empty() {
                return None;
            }
            if filtered.len() == sdu.len() && pb != 0b01 && sdu.len() + 4 <= self.acl_mtu {
                return Some(pkt);
            }
            // Rebuild single-or-fragmented signaling packet for Windows.
            return Some(build_single_acl(handle, CID_SIGNALING, &filtered));
        }

        Some(pkt)
    }

    fn filter_rx_signaling(&mut self, handle: u16, sdu: &[u8]) -> Vec<u8> {
        let mut rest = sdu;
        while !rest.is_empty() {
            if rest.len() < 4 {
                return sdu.to_vec();
            }
            let len = usize::from(u16::from_le_bytes([rest[2], rest[3]]));
            let Some(tail) = rest.get(4 + len..) else {
                return sdu.to_vec();
            };
            rest = tail;
        }
        let mut forward = Vec::new();
        let mut off = 0usize;
        while off + 4 <= sdu.len() {
            let code = sdu[off];
            let id = sdu[off + 1];
            let len = u16::from_le_bytes([sdu[off + 2], sdu[off + 3]]) as usize;
            if off + 4 + len > sdu.len() {
                forward.extend_from_slice(&sdu[off..]);
                break;
            }
            let data = &sdu[off + 4..off + 4 + len];
            if self.try_consume_signaling(handle, code, id, data) {
                off += 4 + len;
                continue;
            }
            forward.extend_from_slice(&sdu[off..off + 4 + len]);
            off += 4 + len;
        }
        forward
    }

    fn try_consume_signaling(&mut self, handle: u16, code: u8, id: u8, data: &[u8]) -> bool {
        let (local_cid, remote_cid, conn_id, cfg_id, disc_id, state) = {
            let Some(link) = self.links.get(&handle) else {
                return false;
            };
            (
                link.local_cid,
                link.remote_cid,
                link.conn_sig_id,
                link.cfg_sig_id,
                link.disc_sig_id,
                link.l2cap_state,
            )
        };
        if local_cid == 0 || id == 0 {
            return false;
        }
        match code {
            L2CAP_COMMAND_REJECT if id == conn_id || id == cfg_id || id == disc_id => {
                // Command Reject does not carry an unambiguous CID.
                if self.links[&handle].windows_id(id) {
                    return false;
                }
                if let Some(link) = self.links.get_mut(&handle) {
                    let bd_addr = link.bd_addr;
                    self.tx_queue.retain(|p| !for_handle(p, handle));
                    link.reset_aap_channel();
                    self.notices.push(MuxNotice::AapClosed { bd_addr });
                }
                true
            }
            L2CAP_CONNECTION_RSP if data.len() >= 8 => {
                let dcid = u16::from_le_bytes([data[0], data[1]]);
                let scid = u16::from_le_bytes([data[2], data[3]]);
                let result = u16::from_le_bytes([data[4], data[5]]);
                if scid != local_cid || id != conn_id || id == 0 {
                    return false;
                }
                if state != ChannelState::WaitConnRsp {
                    return true;
                }
                if result == 1 {
                    // Pending
                    return true;
                }
                if result == 0 && dcid >= 0x40 {
                    let Some(cfg_sig) = self.alloc_sig_id(handle) else {
                        return true;
                    };
                    if let Some(link) = self.links.get_mut(&handle) {
                        link.conn_sig_id = 0;
                        link.remote_cid = dcid;
                        link.cfg_sig_id = cfg_sig;
                        link.l2cap_state = ChannelState::Configuring {
                            local_done: false,
                            remote_done: false,
                        };
                    }
                    // Send Config Request with MTU option (Type 0x01, Len 2, MTU = 672)
                    let mut cfg = [0u8; 8];
                    cfg[0..2].copy_from_slice(&dcid.to_le_bytes());
                    cfg[2..4].copy_from_slice(&0u16.to_le_bytes());
                    cfg[4] = 0x01;
                    cfg[5] = 0x02;
                    cfg[6..8].copy_from_slice(&SYNTHETIC_MTU.to_le_bytes());
                    self.queue_signaling(handle, L2CAP_CONFIG_REQ, cfg_sig, &cfg);
                } else if let Some(link) = self.links.get_mut(&handle) {
                    let bd_addr = link.bd_addr;
                    self.tx_queue.retain(|p| !for_handle(p, handle));
                    link.reset_aap_channel();
                    self.notices.push(MuxNotice::AapClosed { bd_addr });
                }
                true
            }
            L2CAP_CONFIG_REQ if data.len() >= 4 => {
                let dcid = u16::from_le_bytes([data[0], data[1]]);
                if dcid != local_cid
                    || remote_cid < 0x40
                    || !matches!(state, ChannelState::Configuring { .. } | ChannelState::Open)
                {
                    return false;
                }
                let flags = u16::from_le_bytes([data[2], data[3]]);
                let mut rsp = [0u8; 6];
                rsp[0..2].copy_from_slice(&remote_cid.to_le_bytes());
                rsp[2..4].copy_from_slice(&(flags & 0x0001).to_le_bytes());
                rsp[4..6].copy_from_slice(&0u16.to_le_bytes()); // Success
                self.queue_signaling(handle, L2CAP_CONFIG_RSP, id, &rsp);
                if flags & 0x0001 == 0 {
                    self.mark_config_done(handle, false);
                }
                true
            }
            L2CAP_CONFIG_RSP if data.len() >= 6 => {
                let scid = u16::from_le_bytes([data[0], data[1]]);
                if scid != local_cid
                    || id != cfg_id
                    || !matches!(state, ChannelState::Configuring { .. })
                {
                    return false;
                }
                let flags = u16::from_le_bytes([data[2], data[3]]);
                let result = u16::from_le_bytes([data[4], data[5]]);
                if result == 0 && (flags & 0x0001) == 0 {
                    self.mark_config_done(handle, true);
                } else if result != 0 && result != 4 {
                    if let Some(link) = self.links.get_mut(&handle) {
                        let bd_addr = link.bd_addr;
                        self.tx_queue.retain(|p| !for_handle(p, handle));
                        link.reset_aap_channel();
                        self.notices.push(MuxNotice::AapClosed { bd_addr });
                    }
                }
                true
            }
            L2CAP_DISCONNECTION_REQ if data.len() >= 4 => {
                let dcid = u16::from_le_bytes([data[0], data[1]]);
                let scid = u16::from_le_bytes([data[2], data[3]]);
                if dcid != local_cid || scid != remote_cid {
                    return false;
                }
                let mut rsp = [0u8; 4];
                rsp[0..2].copy_from_slice(&dcid.to_le_bytes());
                rsp[2..4].copy_from_slice(&scid.to_le_bytes());
                if let Some(link) = self.links.get_mut(&handle) {
                    let bd_addr = link.bd_addr;
                    self.tx_queue.retain(|p| !for_handle(p, handle));
                    link.reset_aap_channel();
                    self.notices.push(MuxNotice::AapClosed { bd_addr });
                }
                self.queue_signaling(handle, L2CAP_DISCONNECTION_RSP, id, &rsp);
                true
            }
            L2CAP_DISCONNECTION_RSP if data.len() >= 4 => {
                let dcid = u16::from_le_bytes([data[0], data[1]]);
                let scid = u16::from_le_bytes([data[2], data[3]]);
                if scid != local_cid || dcid != remote_cid || id != disc_id || id == 0 {
                    return false;
                }
                if let Some(link) = self.links.get_mut(&handle) {
                    let bd_addr = link.bd_addr;
                    self.tx_queue.retain(|p| !for_handle(p, handle));
                    link.reset_aap_channel();
                    self.notices.push(MuxNotice::AapClosed { bd_addr });
                }
                true
            }
            _ => false,
        }
    }

    fn mark_config_done(&mut self, handle: u16, is_local: bool) {
        let mut became_open = None;
        if let Some(link) = self.links.get_mut(&handle) {
            if let ChannelState::Configuring {
                mut local_done,
                mut remote_done,
            } = link.l2cap_state
            {
                if is_local {
                    local_done = true;
                } else {
                    remote_done = true;
                }
                if local_done && remote_done {
                    link.signal_deadline = None;
                    link.conn_sig_id = 0;
                    link.cfg_sig_id = 0;
                    link.l2cap_state = ChannelState::Open;
                    link.aap.handshake_sent = true;
                    link.aap.subscribed = true;
                    became_open = Some((link.remote_cid, link.bd_addr, link.aap.pid));
                } else {
                    link.l2cap_state = ChannelState::Configuring {
                        local_done,
                        remote_done,
                    };
                }
            }
        }
        if let Some((rcid, bd_addr, pid)) = became_open {
            self.queue_l2cap_sdu(handle, rcid, &HELLO);
            self.queue_l2cap_sdu(handle, rcid, &SUBSCRIBE);
            self.notices.push(MuxNotice::AapReady { bd_addr, pid });
        }
    }

    fn handle_aap_sdu(&mut self, handle: u16, sdu: &[u8]) {
        if let Some(link) = self.links.get_mut(&handle) {
            if !link.encrypted || link.l2cap_state != ChannelState::Open {
                return;
            }
            let outstanding = link.aap.pending_mode;
            if let Some(event) = link.aap.ingest(sdu) {
                if matches!(
                    event,
                    AapEvent::ListeningMode(_) | AapEvent::InvalidListeningMode(_)
                ) {
                    link.mode_revision = link.mode_revision.wrapping_add(1);
                    if !link.mode_sent && outstanding.is_some() {
                        // A physical change has superseded an unissued choice.
                        link.withdraw();
                        self.tx_queue.retain(|p| !is_mode_for(p, handle));
                    }
                    if link.aap.pending_mode.is_none() {
                        link.mode_sent = false;
                        link.mode_deadline = None;
                    }
                }
                self.notices.push(MuxNotice::AapEvent {
                    bd_addr: link.bd_addr,
                    event,
                });
            }
        }
    }
}

pub fn le_bd_addr(bytes: &[u8]) -> u64 {
    let mut addr = 0u64;
    for (i, &b) in bytes.iter().take(6).enumerate() {
        addr |= u64::from(b) << (i * 8);
    }
    addr
}

fn for_handle(pkt: &[u8], h: u16) -> bool {
    pkt.len() >= 2 && u16::from_le_bytes([pkt[0], pkt[1]]) & 0xfff == h
}
fn is_mode_for(pkt: &[u8], h: u16) -> bool {
    for_handle(pkt, h) && pkt.get(8..15) == Some(&[4, 0, 4, 0, 9, 0, 13])
}
fn parse_acl(pkt: &[u8]) -> Option<(u16, u8, &[u8])> {
    if pkt.len() < 4 {
        return None;
    }
    let hdr = u16::from_le_bytes([pkt[0], pkt[1]]);
    let handle = hdr & 0x0fff;
    let pb = ((hdr >> 12) & 0x03) as u8;
    let len = u16::from_le_bytes([pkt[2], pkt[3]]) as usize;
    if pkt.len() != 4 + len {
        return None;
    }
    Some((handle, pb, &pkt[4..4 + len]))
}

fn feed_reasm(slot: &mut Option<Reassembly>, pb: u8, payload: &[u8]) -> Option<(u16, Vec<u8>)> {
    if pb != 0b01 {
        if payload.len() < 4 {
            *slot = None;
            return None;
        }
        let expected_len = u16::from_le_bytes([payload[0], payload[1]]) as usize;
        let cid = u16::from_le_bytes([payload[2], payload[3]]);
        let body = &payload[4..];
        if body.len() >= expected_len {
            *slot = None;
            return Some((cid, body[..expected_len].to_vec()));
        }
        *slot = Some(Reassembly {
            cid,
            expected_len,
            buf: body.to_vec(),
        });
        None
    } else {
        let state = slot.as_mut()?;
        state.buf.extend_from_slice(payload);
        if state.buf.len() >= state.expected_len {
            let mut finished = slot.take()?;
            finished.buf.truncate(finished.expected_len);
            return Some((finished.cid, finished.buf));
        }
        None
    }
}

fn build_single_acl(handle: u16, cid: u16, sdu: &[u8]) -> Vec<u8> {
    let total = 4 + sdu.len();
    let hdr = (handle & 0x0fff) | (0b10 << 12);
    let mut pkt = Vec::with_capacity(4 + total);
    pkt.extend_from_slice(&hdr.to_le_bytes());
    pkt.extend_from_slice(&(total as u16).to_le_bytes());
    pkt.extend_from_slice(&(sdu.len() as u16).to_le_bytes());
    pkt.extend_from_slice(&cid.to_le_bytes());
    pkt.extend_from_slice(sdu);
    pkt
}

#[cfg(test)]
mod tests {
    use super::*;
    mod ordering;

    #[test]
    fn review_two_handle_completion_counts_stay_with_their_own_handle() {
        let addr = 0x0200_0000_0001;
        let mut mux = HciL2capMux::new();
        mux.register_target(addr, 0x200a);
        mux.on_hci_event(&hci_conn_complete(11, addr));
        mux.on_hci_event(&hci_conn_complete(12, addr + 1));
        mux.on_hci_event(&hci_encrypt(11));
        assert_eq!(mux.drain_tx().len(), 1);
        // HCI event 0x13 contains repeated (handle,count) tuples.
        // Link 11 has 5 completions (including one AAP), link 12 has 4.
        let report = [0x13, 9, 2, 11, 0, 5, 0, 12, 0, 4, 0];
        let expected = [0x13, 9, 2, 11, 0, 4, 0, 12, 0, 4, 0];
        assert_eq!(mux.on_hci_event(&report).unwrap(), expected);
    }

    fn hci_conn_complete(handle: u16, addr: u64) -> Vec<u8> {
        let mut p = vec![HCI_EVT_CONN_COMPLETE, 11, 0];
        p.extend_from_slice(&handle.to_le_bytes());
        for i in 0..6 {
            p.push(((addr >> (i * 8)) & 0xff) as u8);
        }
        p.push(0x01); // ACL
        p.push(0x00);
        p
    }

    fn hci_encrypt(handle: u16) -> Vec<u8> {
        let mut p = vec![HCI_EVT_ENCRYPTION_CHANGE, 4, 0];
        p.extend_from_slice(&handle.to_le_bytes());
        p.push(0x01);
        p
    }

    fn acl_rx(handle: u16, pb: u8, payload: &[u8]) -> Vec<u8> {
        let hdr = (handle & 0x0fff) | (u16::from(pb) << 12);
        let mut out = Vec::with_capacity(4 + payload.len());
        out.extend_from_slice(&hdr.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn opens_aap_on_encrypted_airpods_and_strips_private_packets() {
        let addr = 0x0200_0000_0001u64;
        let handle = 0x000b;
        let mut mux = HciL2capMux::new();
        mux.register_target(addr, 0x200a);

        // Windows already uses CID 0x0041 and 0x7ffe for A2DP/AVRCP.
        assert!(mux.on_hci_event(&hci_conn_complete(handle, addr)).is_some());
        let win_l2cap = build_single_acl(
            handle,
            CID_SIGNALING,
            &[0x02, 1, 4, 0, 0x19, 0x00, 0xfe, 0x7f],
        );
        mux.on_windows_acl_tx(&win_l2cap);

        // Encryption triggers synthetic L2CAP Connection Request on PSM 0x1001.
        assert!(mux.on_hci_event(&hci_encrypt(handle)).is_some());
        let tx1 = mux.drain_tx();
        assert_eq!(tx1.len(), 1);
        let (_, _, l2_payload) = parse_acl(&tx1[0]).unwrap();
        let scid = u16::from_le_bytes([l2_payload[10], l2_payload[11]]);
        let sig_id = l2_payload[5];
        assert_ne!(scid, 0x7ffe);
        assert_eq!(u16::from_le_bytes([l2_payload[8], l2_payload[9]]), PSM_AAP);

        // Peer replies with Connection Response (Success, DCID 0x0044) -> stripped from Windows!
        let mut rsp_sdu = vec![L2CAP_CONNECTION_RSP, sig_id, 8, 0];
        rsp_sdu.extend_from_slice(&0x0044u16.to_le_bytes());
        rsp_sdu.extend_from_slice(&scid.to_le_bytes());
        rsp_sdu.extend_from_slice(&0u16.to_le_bytes());
        rsp_sdu.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(
            mux.on_controller_acl_rx(&build_single_acl(handle, CID_SIGNALING, &rsp_sdu)),
            None
        );
        // Mux sends Config Request.
        let tx2 = mux.drain_tx();
        assert_eq!(tx2.len(), 1);
        let cfg_id = parse_acl(&tx2[0]).unwrap().2[5];

        // Peer sends Config Request -> Mux replies & strips.
        let mut peer_cfg = vec![L2CAP_CONFIG_REQ, 0x11, 4, 0];
        peer_cfg.extend_from_slice(&scid.to_le_bytes());
        peer_cfg.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(
            mux.on_controller_acl_rx(&build_single_acl(handle, CID_SIGNALING, &peer_cfg)),
            None
        );
        assert_eq!(mux.drain_tx().len(), 1);

        // Peer sends Config Response -> Mux becomes Open and sends HELLO + SUBSCRIBE!
        let mut peer_cfg_rsp = vec![L2CAP_CONFIG_RSP, cfg_id, 6, 0];
        peer_cfg_rsp.extend_from_slice(&scid.to_le_bytes());
        peer_cfg_rsp.extend_from_slice(&0u16.to_le_bytes());
        peer_cfg_rsp.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(
            mux.on_controller_acl_rx(&build_single_acl(handle, CID_SIGNALING, &peer_cfg_rsp)),
            None
        );
        let handshake_tx = mux.drain_tx();
        assert_eq!(handshake_tx.len(), 2);
        assert_eq!(&parse_acl(&handshake_tx[0]).unwrap().2[4..], &HELLO);
        assert_eq!(&parse_acl(&handshake_tx[1]).unwrap().2[4..], &SUBSCRIBE);

        // Normal Windows A2DP packet passes straight through untouched.
        let win_a2dp = build_single_acl(handle, 0x7ffe, &[0xaa, 0xbb, 0xcc]);
        assert_eq!(
            mux.on_controller_acl_rx(&win_a2dp).as_deref(),
            Some(win_a2dp.as_slice())
        );

        // Split AAP listening-mode notification over 2 HCI ACL fragments -> stripped + parsed!
        let aap_pkt = Mode::Transparent.set_packet();
        let mut l2 = Vec::with_capacity(4 + aap_pkt.len());
        l2.extend_from_slice(&(aap_pkt.len() as u16).to_le_bytes());
        l2.extend_from_slice(&scid.to_le_bytes());
        l2.extend_from_slice(&aap_pkt);
        assert_eq!(
            mux.on_controller_acl_rx(&acl_rx(handle, 0b10, &l2[..8])),
            None
        );
        assert_eq!(
            mux.on_controller_acl_rx(&acl_rx(handle, 0b01, &l2[8..])),
            None
        );
        assert_eq!(
            mux.link_by_addr(addr).unwrap().aap.mode,
            Some(Mode::Transparent)
        );

        // Mode switch command transmits over remote_cid 0x0044.
        mux.set_mode(addr, Mode::Cancel).unwrap();
        let set_tx = mux.drain_tx();
        assert_eq!(set_tx.len(), 1);
        let (_, _, set_l2) = parse_acl(&set_tx[0]).unwrap();
        assert_eq!(u16::from_le_bytes([set_l2[2], set_l2[3]]), 0x0044);
        assert_eq!(&set_l2[4..], &Mode::Cancel.set_packet());

        // Number of Completed Packets compensates injected credits!
        // Total injected packets = 1 (ConnReq) + 1 (CfgReq) + 1 (CfgRsp) + 2 (Hello/Sub) + 1 (Set) = 6.
        assert_eq!(mux.link_by_addr(addr).unwrap().injected_pending, 6);
        // Suppose controller reports 8 completed (6 ours + 2 Windows):
        let evt = [HCI_EVT_NUM_COMPLETED_PACKETS, 5, 1, 0x0b, 0x00, 8, 0];
        let filtered = mux.on_hci_event(&evt).unwrap();
        assert_eq!(
            filtered,
            vec![HCI_EVT_NUM_COMPLETED_PACKETS, 5, 1, 0x0b, 0x00, 2, 0]
        );
        assert_eq!(mux.link_by_addr(addr).unwrap().injected_pending, 0);
    }
}
