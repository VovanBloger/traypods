//! In-memory USB, host and headset equivalents. No addresses, input bytes or
//! adapter handles are read from the machine. Only generated sample patterns.
use crate::{
    guard::{Binding, Fault, GuardResult, Host, Instance, Lease},
    protocol::Mode,
    proxy::UsbHciTransport,
    session::{Session, State},
    usbip::*,
    voice::{Channel, Completion, Format, Packet, Transfer, VoiceIo},
    Result,
};
use alloc::{collections::VecDeque, vec::Vec};
use core::num::NonZeroU64;
pub const ADDR: u64 = 0x0200_0000_0001;
pub fn id(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
pub fn device() -> Instance {
    Instance {
        device: id(7),
        original_driver: id(11),
    }
}
pub struct Machine {
    pub current: Binding,
    record: Option<Lease>,
    pub claims: u32,
    pub restores: u32,
    pub block_write: bool,
    pub fault_claim: bool,
    pub fail_restore: bool,
}
impl Machine {
    pub fn new() -> Self {
        Self::default()
    }
    fn verify(&self, l: Lease) -> GuardResult<()> {
        if self.record == Some(l) && l.target == device() {
            Ok(())
        } else {
            Err(Fault::Conflict)
        }
    }
}
impl Default for Machine {
    fn default() -> Self {
        Self {
            current: Binding::Original,
            record: None,
            claims: 0,
            restores: 0,
            block_write: false,
            fault_claim: false,
            fail_restore: false,
        }
    }
}
impl Host for Machine {
    fn record(&self) -> GuardResult<Option<Lease>> {
        Ok(self.record)
    }
    fn binding(&self, x: Instance) -> Binding {
        if x == device() {
            self.current
        } else {
            Binding::Missing
        }
    }
    fn arm(&mut self, l: Lease) -> GuardResult<()> {
        if self.block_write || self.record.is_some() {
            return Err(Fault::Journal);
        }
        self.record = Some(l);
        Ok(())
    }
    fn renew(&mut self, old: Lease, new: Lease) -> GuardResult<()> {
        self.verify(old)?;
        if self.block_write {
            return Err(Fault::Journal);
        }
        self.record = Some(new);
        Ok(())
    }
    fn claim(&mut self, l: Lease) -> GuardResult<()> {
        self.verify(l)?;
        if self.current != Binding::Original {
            return Err(Fault::Conflict);
        }
        self.claims += 1;
        self.current = Binding::Owned(l.generation);
        if self.fault_claim {
            Err(Fault::Claim)
        } else {
            Ok(())
        }
    }
    fn restore(&mut self, l: Lease) -> GuardResult<()> {
        self.verify(l)?;
        if self.current != Binding::Owned(l.generation) {
            return Err(Fault::Conflict);
        }
        if !self.fail_restore {
            self.restores += 1;
            self.current = Binding::Original;
        }
        Ok(())
    }
    fn disarm(&mut self, l: Lease) -> GuardResult<()> {
        self.verify(l)?;
        if self.block_write {
            return Err(Fault::Journal);
        }
        if self.current != Binding::Original {
            return Err(Fault::Verify);
        }
        self.record = None;
        Ok(())
    }
}
#[derive(Default)]
pub struct Radio {
    pub events: VecDeque<Vec<u8>>,
    pub inbound: VecDeque<Vec<u8>>,
    pub voice: VecDeque<Completion>,
    pub sent: usize,
    pub received: usize,
    pub alt: u8,
    pub calls: u32,
    pub drop_ack: bool,
    pub drop_transfer: bool,
    pub fail_drain: bool,
    pub fail_stop: bool,
    pub fail_write: bool,
    pub private_writes: u32,
    pub drained: bool,
    pub peers: [Peer; 2],
}
#[derive(Default)]
pub struct Peer {
    cid: u16,
    pub mode: u8,
    pub commands: u32,
}
pub const MAX: u16 = 11;
pub const PRO: u16 = 12;
pub const MINI: u16 = 13;
pub const STATION: u16 = 14;

pub fn conn(handle: u16, addr: u64) -> Vec<u8> {
    let mut p = vec![3, 11, 0];
    p.extend(handle.to_le_bytes());
    p.extend(&addr.to_le_bytes()[..6]);
    p.extend([1, 0]);
    p
}
pub fn acl(handle: u16, cid: u16, data: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(data.len() + 8);
    v.extend((handle | 0x2000).to_le_bytes());
    v.extend(((data.len() + 4) as u16).to_le_bytes());
    v.extend((data.len() as u16).to_le_bytes());
    v.extend(cid.to_le_bytes());
    v.extend_from_slice(data);
    v
}
pub fn mode_report(v: u8) -> [u8; 11] {
    [4, 0, 4, 0, 9, 0, 13, v, 0, 0, 0]
}
impl Radio {
    pub fn new() -> Self {
        let mut r = Self::default();
        r.peers[0].mode = 3;
        r.peers[1].mode = 1;
        r
    }
    pub fn connect(&mut self, h: u16) {
        self.events.push_back(conn(h, ADDR + u64::from(h - MAX)));
        self.events.push_back(vec![8, 4, 0, h as u8, 0, 1]);
    }
    pub fn button(&mut self, h: u16, v: u8) {
        let peer = &mut self.peers[usize::from(h - MAX)];
        peer.mode = v;
        self.inbound.push_back(acl(h, peer.cid, &mode_report(v)));
    }
    pub fn prepare(&mut self) {
        self.events
            .push_back(vec![14, 11, 1, 5, 16, 0, 0xfd, 3, 0, 8, 0, 0, 0]);
        for h in MAX..=STATION {
            self.connect(h);
        }
    }
}
impl VoiceIo for Radio {
    fn select_alt(&mut self, alt: u8) -> Result<Option<Format>> {
        if alt == 0 {
            if self.fail_stop {
                return Err("mock stop failed");
            }
            self.alt = 0;
            return Ok(None);
        }
        let bytes = *([0, 9, 17, 25, 33, 49]
            .get(alt as usize)
            .ok_or("alternate setting")?);
        let channel = Channel {
            endpoint: 3,
            interval: 1,
            bytes,
        };
        self.alt = alt;
        self.calls += 1;
        Ok(Some(Format {
            input: channel,
            output: channel,
        }))
    }
    fn start_voice(&mut self, t: Transfer) -> Result<()> {
        if self.alt == 0 {
            return Err("voice stopped");
        }
        if self.drop_transfer {
            return Ok(());
        }
        let mut n = 0;
        let packets = t
            .lengths
            .iter()
            .map(|&len| {
                let p = Packet {
                    offset: n,
                    length: len as u32,
                    status: 0,
                };
                n += u32::from(len);
                p
            })
            .collect();
        let data = if t.input {
            let data = (0..n as usize)
                .map(|i| pattern(i + self.received, 0xd3))
                .collect();
            self.received += n as usize;
            data
        } else {
            if t.data.len() != n as usize
                || !t
                    .data
                    .iter()
                    .enumerate()
                    .all(|(i, &b)| b == pattern(self.sent + i, 0x51))
            {
                return Err("voice payload changed");
            }
            self.sent += t.data.len();
            Vec::new()
        };
        self.voice.push_back(Completion {
            token: t.token,
            packets,
            data,
            status: 0,
        });
        Ok(())
    }
    fn take_voice(&mut self) -> Result<Option<Completion>> {
        Ok(self.voice.pop_front())
    }
    fn cancel_voice(&mut self, token: u64) -> Result<()> {
        self.voice.retain(|c| c.token != token);
        Ok(())
    }
}
/// Two independent synthetic streams. Standard SCO framing, 48 bytes per frame.
fn pattern(index: usize, seed: u8) -> u8 {
    match index % 51 {
        0 => 22,
        1 => 0,
        2 => 48,
        _ => (index as u8).wrapping_mul(17) ^ seed,
    }
}
impl UsbHciTransport for Radio {
    fn descriptor(&self) -> UsbDeviceDesc {
        let mut d = UsbDeviceDesc {
            path: [0; 256],
            busid: [0; 32],
            busnum: 1,
            devnum: 1,
            speed: USB_SPEED_FULL,
            id_vendor: 0x1234,
            id_product: 0x7001,
            bcd_device: 1,
            device_class: 0xe0,
            device_subclass: 1,
            device_protocol: 1,
            configuration_value: 1,
            num_configurations: 1,
            interfaces: vec![
                UsbInterfaceDesc {
                    class: 0xe0,
                    subclass: 1,
                    protocol: 1
                };
                2
            ],
        };
        d.set_path("/lab/usb/1-1");
        d.set_busid("1-1");
        d
    }
    fn quiesce(&mut self) -> Result<()> {
        self.drained = true;
        self.alt = 0;
        self.voice.clear();
        self.events.clear();
        self.inbound.clear();
        if self.fail_drain {
            Err("fake drain error")
        } else {
            Ok(())
        }
    }
    fn control_transfer(
        &mut self,
        setup: [u8; 8],
        input: bool,
        out: &[u8],
        size: usize,
    ) -> Result<Vec<u8>> {
        // A virtual host can enumerate the simulated radio independently of
        // the USB/IP import record. No USB descriptor is read from Windows.
        if !out.is_empty() || size != usize::from(u16::from_le_bytes([setup[6], setup[7]])) {
            return Err("fixture control length");
        }
        if !input && setup == [0, 9, 1, 0, 0, 0, 0, 0] {
            return Ok(Vec::new());
        }
        if !input {
            return Err("unexpected control");
        }
        let mut bytes = match &setup[..6] {
            [128, 6, 0, 1, 0, 0] => vec![
                18, 1, 0, 2, 0xe0, 1, 1, 64, 0x34, 0x12, 1, 0x70, 1, 0, 0, 0, 0, 1,
            ],
            [128, 6, 0, 2, 0, 0] => {
                let mut cfg = vec![
                    9, 2, 0, 0, 2, 1, 0, 128, 50, 9, 4, 0, 0, 3, 0xe0, 1, 1, 0, 7, 5, 0x81, 3, 16,
                    0, 1, 7, 5, 0x82, 2, 64, 0, 0, 7, 5, 2, 2, 64, 0, 0,
                ];
                for (i, bytes) in [0, 9, 17, 25, 33, 49].into_iter().enumerate() {
                    cfg.extend([
                        9, 4, 1, i as u8, 2, 0xe0, 1, 1, 0, 7, 5, 0x83, 1, bytes, 0, 1, 7, 5, 3, 1,
                        bytes, 0, 1,
                    ]);
                }
                let len = (cfg.len() as u16).to_le_bytes();
                cfg[2..4].copy_from_slice(&len);
                cfg
            }
            _ => return Err("unexpected control"),
        };
        bytes.truncate(size);
        Ok(bytes)
    }
    fn poll_hci_event(&mut self) -> Result<Option<Vec<u8>>> {
        Ok(self.events.pop_front())
    }
    fn poll_acl_in(&mut self) -> Result<Option<Vec<u8>>> {
        Ok(self.inbound.pop_front())
    }
    fn bulk_out_acl(&mut self, p: &[u8]) -> Result<()> {
        if self.fail_write {
            return Err("mock USB disconnect");
        }
        if p.len() < 8 {
            return Err("short ACL");
        }
        let h = u16::from_le_bytes([p[0], p[1]]) & 0xfff;
        let cid = u16::from_le_bytes([p[6], p[7]]);
        let body = &p[8..];
        self.events.push_back(vec![19, 5, 1, h as u8, 0, 1, 0]);
        // Other headsets and speakers echo ordinary payloads, never AAP.
        if cid == 0x44 {
            self.inbound.push_back(p.to_vec());
            return Ok(());
        }
        let Some(peer) = h
            .checked_sub(MAX)
            .and_then(|i| self.peers.get_mut(i as usize))
        else {
            return Err("private write aimed at speaker");
        };
        self.private_writes += 1;
        match (cid, body) {
            (1, [2, id, 4, 0, 1, 16, lo, hi]) => {
                peer.cid = u16::from_le_bytes([*lo, *hi]);
                self.inbound
                    .push_back(acl(h, 1, &[3, *id, 8, 0, 85, 0, *lo, *hi, 0, 0, 0, 0]));
                self.inbound
                    .push_back(acl(h, 1, &[4, 39, 4, 0, *lo, *hi, 0, 0]));
            }
            (1, [4, id, 8, 0, 85, 0, ..]) => {
                let [lo, hi] = peer.cid.to_le_bytes();
                self.inbound
                    .push_back(acl(h, 1, &[5, *id, 6, 0, lo, hi, 0, 0, 0, 0]));
            }
            (1, [5, 39, 6, 0, 85, 0, 0, 0, 0, 0]) => {}
            (85, [0, 0, 4, 0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]) => {}
            (85, [4, 0, 4, 0, 15, 0, 255, 255, 255, 255]) => {
                self.inbound
                    .push_back(acl(h, peer.cid, &mode_report(peer.mode)));
            }
            (85, [4, 0, 4, 0, 9, 0, 13, v @ 1..=3, 0, 0, 0]) => {
                peer.commands += 1;
                if !self.drop_ack {
                    peer.mode = *v;
                    self.inbound.push_back(acl(h, peer.cid, &mode_report(*v)));
                }
            }
            _ => return Err("unknown emulator command"),
        }
        Ok(())
    }
}
pub fn import() -> Vec<u8> {
    let mut v = vec![1, 17, 128, 3, 0, 0, 0, 0];
    v.extend(b"1-1");
    v.resize(40, 0);
    v
}
pub fn attach(s: &mut Session<Radio>, ms: u64) -> Result<()> {
    let r = s.step(&import(), ms)?;
    if s.state() != State::Attached || r.len() != 1 || r[0].len() != 320 {
        return Err("invalid import");
    }
    Ok(())
}
pub fn input(seq: u32, ep: u32) -> UsbipCommand {
    UsbipCommand::Submit(CmdSubmit {
        devid: 65537,
        seqnum: seq,
        ep,
        direction: 1,
        transfer_flags: 0,
        transfer_buffer_length: 1028,
        start_frame: 0,
        number_of_packets: -1,
        interval: 0,
        setup: [0; 8],
        payload: vec![],
        iso: vec![],
    })
}

pub mod call;
mod frames;
pub use frames::{
    alt as fixture_alt, batch as fixture_batch, read as fixture_read, verify as fixture_verify,
};

#[cfg(test)]
mod tests;
