//! USB/IP v1.1.1 wire format, https://docs.kernel.org/usb/usbip_protocol.html
//! No external crate dependencies.

use alloc::vec::Vec;

pub const USBIP_VERSION: u16 = 0x0111;

pub const OP_REQ_DEVLIST: u16 = 0x8005;
pub const OP_REP_DEVLIST: u16 = 0x0005;
pub const OP_REQ_IMPORT: u16 = 0x8003;
pub const OP_REP_IMPORT: u16 = 0x0003;

pub const USBIP_CMD_SUBMIT: u32 = 0x0000_0001;
pub const USBIP_CMD_UNLINK: u32 = 0x0000_0002;
pub const USBIP_RET_SUBMIT: u32 = 0x0000_0003;
pub const USBIP_RET_UNLINK: u32 = 0x0000_0004;

pub const USBIP_DIR_OUT: u32 = 0;
pub const USBIP_DIR_IN: u32 = 1;

pub const USB_SPEED_LOW: u32 = 1;
pub const USB_SPEED_FULL: u32 = 2;
pub const USB_SPEED_HIGH: u32 = 3;
pub const USB_SPEED_SUPER: u32 = 5;

pub const HEADER_SIZE: usize = 48;
pub const ISO_DESC_SIZE: usize = 16;
pub const MAX_ISO: usize = 128;
pub const MAX_TRANSFER: usize = 64 * 1024;
pub const MAX_COMMAND: usize = HEADER_SIZE + MAX_TRANSFER + MAX_ISO * ISO_DESC_SIZE;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsbInterfaceDesc {
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsbDeviceDesc {
    pub path: [u8; 256],
    pub busid: [u8; 32],
    pub busnum: u32,
    pub devnum: u32,
    pub speed: u32,
    pub id_vendor: u16,
    pub id_product: u16,
    pub bcd_device: u16,
    pub device_class: u8,
    pub device_subclass: u8,
    pub device_protocol: u8,
    pub configuration_value: u8,
    pub num_configurations: u8,
    pub interfaces: Vec<UsbInterfaceDesc>,
}

impl UsbDeviceDesc {
    pub fn set_busid(&mut self, text: &str) {
        self.busid.fill(0);
        let bytes = text.as_bytes();
        let n = bytes.len().min(31);
        self.busid[..n].copy_from_slice(&bytes[..n]);
    }

    pub fn set_path(&mut self, text: &str) {
        self.path.fill(0);
        let bytes = text.as_bytes();
        let n = bytes.len().min(255);
        self.path[..n].copy_from_slice(&bytes[..n]);
    }

    pub fn busid_str(&self) -> &str {
        let len = self.busid.iter().position(|&b| b == 0).unwrap_or(32);
        core::str::from_utf8(&self.busid[..len]).unwrap_or("")
    }

    pub fn devid(&self) -> u32 {
        (self.busnum << 16) | (self.devnum & 0xffff)
    }

    fn encode_header(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.path);
        out.extend_from_slice(&self.busid);
        out.extend_from_slice(&self.busnum.to_be_bytes());
        out.extend_from_slice(&self.devnum.to_be_bytes());
        out.extend_from_slice(&self.speed.to_be_bytes());
        out.extend_from_slice(&self.id_vendor.to_be_bytes());
        out.extend_from_slice(&self.id_product.to_be_bytes());
        out.extend_from_slice(&self.bcd_device.to_be_bytes());
        out.push(self.device_class);
        out.push(self.device_subclass);
        out.push(self.device_protocol);
        out.push(self.configuration_value);
        out.push(self.num_configurations);
        out.push(self.interfaces.len().min(255) as u8);
    }

    pub fn encode(&self, out: &mut Vec<u8>) {
        self.encode_header(out);
        for iface in self.interfaces.iter().take(255) {
            out.push(iface.class);
            out.push(iface.subclass);
            out.push(iface.protocol);
            out.push(0);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpCommon {
    pub version: u16,
    pub code: u16,
    pub status: u32,
}

impl OpCommon {
    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < 8 {
            return None;
        }
        Some(Self {
            version: u16::from_be_bytes([buf[0], buf[1]]),
            code: u16::from_be_bytes([buf[2], buf[3]]),
            status: u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]),
        })
    }

    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.version.to_be_bytes());
        out.extend_from_slice(&self.code.to_be_bytes());
        out.extend_from_slice(&self.status.to_be_bytes());
    }
}

pub fn encode_devlist_reply(devices: &[UsbDeviceDesc]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + devices.len() * 320);
    OpCommon {
        version: USBIP_VERSION,
        code: OP_REP_DEVLIST,
        status: 0,
    }
    .encode(&mut out);
    out.extend_from_slice(&(devices.len() as u32).to_be_bytes());
    for d in devices {
        d.encode(&mut out);
    }
    out
}

pub fn encode_import_reply(device: Option<&UsbDeviceDesc>) -> Vec<u8> {
    let mut out = Vec::with_capacity(328);
    OpCommon {
        version: USBIP_VERSION,
        code: OP_REP_IMPORT,
        status: if device.is_some() { 0 } else { 1 },
    }
    .encode(&mut out);
    if let Some(d) = device {
        // OP_REP_IMPORT ends at bNumInterfaces, unlike OP_REP_DEVLIST.
        d.encode_header(&mut out);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IsoPacketDesc {
    pub offset: u32,
    pub length: u32,
    pub actual_length: u32,
    pub status: u32,
}

impl IsoPacketDesc {
    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < ISO_DESC_SIZE {
            return None;
        }
        Some(Self {
            offset: u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]),
            length: u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]),
            actual_length: u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]),
            status: u32::from_be_bytes([buf[12], buf[13], buf[14], buf[15]]),
        })
    }

    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.offset.to_be_bytes());
        out.extend_from_slice(&self.length.to_be_bytes());
        out.extend_from_slice(&self.actual_length.to_be_bytes());
        out.extend_from_slice(&self.status.to_be_bytes());
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CmdSubmit {
    pub seqnum: u32,
    pub devid: u32,
    pub direction: u32,
    pub ep: u32,
    pub transfer_flags: u32,
    pub transfer_buffer_length: u32,
    pub start_frame: i32,
    pub number_of_packets: i32,
    pub interval: i32,
    pub setup: [u8; 8],
    pub payload: Vec<u8>,
    pub iso: Vec<IsoPacketDesc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CmdUnlink {
    pub seqnum: u32,
    pub devid: u32,
    pub direction: u32,
    pub ep: u32,
    pub unlink_seqnum: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsbipCommand {
    Submit(CmdSubmit),
    Unlink(CmdUnlink),
}

fn be_u32(buf: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ])
}

fn be_i32(buf: &[u8], offset: usize) -> i32 {
    i32::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ])
}

/// Decodes one complete USB/IP command PDU from `buf`.
/// Returns `Ok(None)` if more TCP bytes are needed, or `Err` on malformed framing.
pub fn decode_command(buf: &[u8]) -> Result<Option<(UsbipCommand, usize)>, &'static str> {
    if buf.len() < HEADER_SIZE {
        return Ok(None);
    }
    let command = be_u32(buf, 0);
    let seqnum = be_u32(buf, 4);
    let devid = be_u32(buf, 8);
    let direction = be_u32(buf, 12);
    let ep = be_u32(buf, 16);

    if direction > 1 || ep > 15 {
        return Err("unknown endpoint or direction");
    }
    match command {
        USBIP_CMD_SUBMIT => {
            let transfer_flags = be_u32(buf, 20);
            let transfer_buffer_length = be_u32(buf, 24);
            if transfer_buffer_length as usize > MAX_TRANSFER {
                return Err("urb buffer too large");
            }
            let start_frame = be_i32(buf, 28);
            let number_of_packets = be_i32(buf, 32);
            if !(-1..=MAX_ISO as i32).contains(&number_of_packets) {
                return Err("invalid iso packet count");
            }
            let interval = be_i32(buf, 36);
            let mut setup = [0u8; 8];
            setup.copy_from_slice(&buf[40..48]);

            let out_len = if direction == USBIP_DIR_OUT {
                transfer_buffer_length as usize
            } else {
                0
            };
            // Linux specifies -1 for non-ISO, some Windows peers send 0.
            let packet_count = number_of_packets.max(0) as usize;
            let iso_len = packet_count * ISO_DESC_SIZE;
            let total = HEADER_SIZE + out_len + iso_len;
            if buf.len() < total {
                return Ok(None);
            }
            let payload = buf[HEADER_SIZE..HEADER_SIZE + out_len].to_vec();
            let mut iso = Vec::with_capacity(packet_count);
            let iso_base = HEADER_SIZE + out_len;
            for i in 0..packet_count {
                iso.push(
                    IsoPacketDesc::decode(&buf[iso_base + i * ISO_DESC_SIZE..])
                        .ok_or("bad iso descriptor")?,
                );
            }
            Ok(Some((
                UsbipCommand::Submit(CmdSubmit {
                    seqnum,
                    devid,
                    direction,
                    ep,
                    transfer_flags,
                    transfer_buffer_length,
                    start_frame,
                    number_of_packets,
                    interval,
                    setup,
                    payload,
                    iso,
                }),
                total,
            )))
        }
        USBIP_CMD_UNLINK => {
            let unlink_seqnum = be_u32(buf, 20);
            Ok(Some((
                UsbipCommand::Unlink(CmdUnlink {
                    seqnum,
                    devid,
                    direction,
                    ep,
                    unlink_seqnum,
                }),
                HEADER_SIZE,
            )))
        }
        _ => Err("unknown usbip command"),
    }
}

pub struct RetSubmit<'a> {
    pub seqnum: u32,
    pub direction: u32,
    pub status: i32,
    pub actual_length: u32,
    pub start_frame: i32,
    pub error_count: i32,
    pub payload: &'a [u8],
    pub iso: &'a [IsoPacketDesc],
}

impl<'a> RetSubmit<'a> {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&USBIP_RET_SUBMIT.to_be_bytes());
        out.extend_from_slice(&self.seqnum.to_be_bytes());
        out.extend_from_slice(&[0; 12]); // reserved in both replies
        out.extend_from_slice(&self.status.to_be_bytes());
        out.extend_from_slice(&self.actual_length.to_be_bytes());
        out.extend_from_slice(&self.start_frame.to_be_bytes());
        let count = if self.iso.is_empty() {
            -1i32
        } else {
            self.iso.len() as i32
        };
        out.extend_from_slice(&count.to_be_bytes());
        out.extend_from_slice(&self.error_count.to_be_bytes());
        out.extend_from_slice(&[0u8; 8]);
        if self.direction == USBIP_DIR_IN && !self.payload.is_empty() {
            let n = self.payload.len().min(self.actual_length as usize);
            out.extend_from_slice(&self.payload[..n]);
        }
        for desc in self.iso {
            desc.encode(out);
        }
    }
}

pub fn encode_ret_unlink(seqnum: u32, status: i32) -> [u8; 48] {
    let mut out = [0u8; 48];
    out[0..4].copy_from_slice(&USBIP_RET_UNLINK.to_be_bytes());
    out[4..8].copy_from_slice(&seqnum.to_be_bytes());
    out[20..24].copy_from_slice(&status.to_be_bytes());
    out
}

impl CmdSubmit {
    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        if self.direction > 1
            || self.ep > 15
            || self.transfer_buffer_length as usize > MAX_TRANSFER
            || self.number_of_packets < -1
            || self.number_of_packets.max(0) as usize != self.iso.len()
            || self.iso.len() > MAX_ISO
            || (self.direction == USBIP_DIR_IN && !self.payload.is_empty())
            || (self.direction == USBIP_DIR_OUT
                && self.payload.len() != self.transfer_buffer_length as usize)
        {
            return Err("invalid request layout");
        }
        Ok(())
    }
    pub(crate) fn reply(&self, status: i32, n: u32, data: &[u8], iso: &[IsoPacketDesc]) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_SIZE + data.len() + iso.len() * ISO_DESC_SIZE);
        RetSubmit {
            seqnum: self.seqnum,
            direction: self.direction,
            status,
            actual_length: n,
            start_frame: if iso.is_empty() { 0 } else { self.start_frame },
            error_count: iso.iter().filter(|p| p.status != 0).count() as i32,
            payload: data,
            iso,
        }
        .encode(&mut out);
        out
    }
    pub(crate) fn fail(&self, code: i32) -> Vec<u8> {
        let mut iso = self.iso.clone();
        for d in &mut iso {
            d.actual_length = 0;
            d.status = code as u32;
        }
        self.reply(code, 0, &[], &iso)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_devlist_and_import_headers() {
        let mut dev = UsbDeviceDesc {
            path: [0; 256],
            busid: [0; 32],
            busnum: 1,
            devnum: 14,
            speed: USB_SPEED_HIGH,
            id_vendor: 0x8087,
            id_product: 0x0033,
            bcd_device: 0x0000,
            device_class: 0xe0,
            device_subclass: 0x01,
            device_protocol: 0x01,
            configuration_value: 1,
            num_configurations: 1,
            interfaces: vec![
                UsbInterfaceDesc {
                    class: 0xe0,
                    subclass: 0x01,
                    protocol: 0x01,
                },
                UsbInterfaceDesc {
                    class: 0xe0,
                    subclass: 0x01,
                    protocol: 0x01,
                },
            ],
        };
        dev.set_path("/sys/devices/pci0000:00/usb1/1-14");
        dev.set_busid("1-14");
        assert_eq!(dev.busid_str(), "1-14");
        assert_eq!(dev.devid(), 0x0001_000e);

        let list = encode_devlist_reply(core::slice::from_ref(&dev));
        let hdr = OpCommon::decode(&list).unwrap();
        assert_eq!(hdr.version, USBIP_VERSION);
        assert_eq!(hdr.code, OP_REP_DEVLIST);
        assert_eq!(hdr.status, 0);
        // 8 byte op_common + 4 byte count + 312 byte device + 2*4 interface bytes = 332
        assert_eq!(list.len(), 332);

        let imp = encode_import_reply(Some(&dev));
        assert_eq!(imp.len(), 320);
        let err_imp = encode_import_reply(None);
        assert_eq!(err_imp.len(), 8);
        assert_eq!(OpCommon::decode(&err_imp).unwrap().status, 1);
    }

    #[test]
    fn decodes_submit_and_unlink_pdus() {
        let mut raw = vec![0u8; 48];
        raw[0..4].copy_from_slice(&USBIP_CMD_SUBMIT.to_be_bytes());
        raw[4..8].copy_from_slice(&42u32.to_be_bytes());
        raw[8..12].copy_from_slice(&0x0001_000eu32.to_be_bytes());
        raw[12..16].copy_from_slice(&USBIP_DIR_OUT.to_be_bytes());
        raw[16..20].copy_from_slice(&2u32.to_be_bytes());
        raw[24..28].copy_from_slice(&5u32.to_be_bytes());
        raw.extend_from_slice(&[1, 2, 3, 4, 5]);

        let (cmd, used) = decode_command(&raw).unwrap().unwrap();
        assert_eq!(used, 53);
        let UsbipCommand::Submit(sub) = cmd else {
            panic!("expected submit");
        };
        assert_eq!(sub.seqnum, 42);
        assert_eq!(sub.ep, 2);
        assert_eq!(sub.payload, vec![1, 2, 3, 4, 5]);

        let mut ret = Vec::new();
        RetSubmit {
            seqnum: 42,
            direction: USBIP_DIR_IN,
            status: 0,
            actual_length: 3,
            start_frame: 0,
            error_count: 0,
            payload: &[9, 8, 7, 6],
            iso: &[],
        }
        .encode(&mut ret);
        assert_eq!(ret.len(), 51);
        assert_eq!(&ret[48..], &[9, 8, 7]);
    }
}
