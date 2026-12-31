//! Optional library transport. It cannot find, open, install or bind a radio.
//! Only the owner of a verified, already-opened file can construct this type.
//! Compiled separately from the lab. Unit tests substitute ALL device calls.
use crate::{
    proxy::{Interest, UsbHciTransport},
    usbip::{UsbDeviceDesc, UsbInterfaceDesc, USB_SPEED_FULL, USB_SPEED_HIGH},
    voice::{Channel, Completion, Format, Packet, Transfer, VoiceIo},
    Result,
};
use alloc::{rc::Rc, vec::Vec};
use core::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Devices::Usb::{
        FullSpeed, HighSpeed, UsbdPipeTypeBulk, UsbdPipeTypeInterrupt, UsbdPipeTypeIsochronous,
        DEVICE_SPEED, USBD_ISO_PACKET_DESCRIPTOR, USB_CONFIGURATION_DESCRIPTOR,
        USB_CONFIGURATION_DESCRIPTOR_TYPE, USB_DEVICE_DESCRIPTOR, USB_DEVICE_DESCRIPTOR_TYPE,
        USB_INTERFACE_DESCRIPTOR, WINUSB_INTERFACE_HANDLE, WINUSB_PIPE_INFORMATION_EX,
        WINUSB_SETUP_PACKET,
    },
    Foundation::{HANDLE, INVALID_HANDLE_VALUE},
    System::IO::OVERLAPPED,
};
#[cfg(not(test))]
use windows_sys::Win32::{
    Devices::Usb::{
        WinUsb_ControlTransfer, WinUsb_Free, WinUsb_GetAssociatedInterface,
        WinUsb_GetCurrentAlternateSetting, WinUsb_GetDescriptor, WinUsb_GetOverlappedResult,
        WinUsb_Initialize, WinUsb_QueryDeviceInformation, WinUsb_QueryInterfaceSettings,
        WinUsb_QueryPipeEx, WinUsb_ReadIsochPipeAsap, WinUsb_ReadPipe, WinUsb_RegisterIsochBuffer,
        WinUsb_SetCurrentAlternateSetting, WinUsb_UnregisterIsochBuffer, WinUsb_WriteIsochPipeAsap,
        WinUsb_WritePipe,
    },
    Foundation::{CloseHandle, GetLastError},
    System::{
        Threading::{CreateEventW, ResetEvent, WaitForSingleObject},
        IO::CancelIoEx,
    },
};
#[cfg(test)]
mod fake;
#[cfg(test)]
use fake::*;
mod io;
mod iso;
#[cfg(test)]
mod tests;
use io::{Io, Reader};
use iso::Slot;

struct Device {
    file: HANDLE,
    main: WINUSB_INTERFACE_HANDLE,
    voice: WINUSB_INTERFACE_HANDLE,
    held: core::cell::RefCell<Vec<Vec<u8>>>,
}
impl Drop for Device {
    fn drop(&mut self) {
        // All operations hold an Rc until they have finished cancellation.
        unsafe {
            if !self.voice.is_null() {
                WinUsb_Free(self.voice);
            }
            if !self.main.is_null() {
                WinUsb_Free(self.main);
            }
            CloseHandle(self.file);
        }
    }
}
impl Device {
    fn bind(file: HANDLE) -> Result<Self> {
        let mut d = Self {
            file,
            main: null_mut(),
            voice: null_mut(),
            held: Default::default(),
        };
        let mut main = null_mut();
        if unsafe { WinUsb_Initialize(file, &mut main) } == 0 || main.is_null() {
            return Err("WinUSB initialization");
        }
        d.main = main;
        let mut voice = null_mut();
        if unsafe { WinUsb_GetAssociatedInterface(main, 0, &mut voice) } == 0 || voice.is_null() {
            return Err("no dedicated audio interface");
        }
        d.voice = voice;
        if d.selected()? != 0 {
            return Err("voice interface in use");
        }
        Ok(d)
    }
    fn selected(&self) -> Result<u8> {
        let mut alt = 0;
        if unsafe { WinUsb_GetCurrentAlternateSetting(self.voice, &mut alt) } == 0 {
            return Err("cannot verify voice setting");
        }
        Ok(alt)
    }
    fn select(&self, alt: u8) -> Result<()> {
        if self.selected()? != alt
            && unsafe { WinUsb_SetCurrentAlternateSetting(self.voice, alt) } == 0
        {
            return Err("voice setting rejected");
        }
        if self.selected()? != alt {
            return Err("unexpected voice setting");
        }
        Ok(())
    }
    fn interface(&self, index: u8, alt: u8) -> Result<WINUSB_INTERFACE_HANDLE> {
        let h = if index == 0 { self.main } else { self.voice };
        let mut info = USB_INTERFACE_DESCRIPTOR::default();
        if unsafe { WinUsb_QueryInterfaceSettings(h, alt, &mut info) } == 0
            || info.bInterfaceNumber != index
            || info.bAlternateSetting != alt
            || (
                info.bInterfaceClass,
                info.bInterfaceSubClass,
                info.bInterfaceProtocol,
            ) != (0xe0, 1, 1)
            || !matches!(
                (index, alt, info.bNumEndpoints),
                (0, 0, 3) | (1, 0, 0) | (1, _, 2)
            )
        {
            return Err("unexpected HCI interface");
        }
        Ok(h)
    }
    fn pipe(
        &self,
        h: WINUSB_INTERFACE_HANDLE,
        alt: u8,
        index: u8,
    ) -> Result<WINUSB_PIPE_INFORMATION_EX> {
        let mut pipe = WINUSB_PIPE_INFORMATION_EX::default();
        if unsafe { WinUsb_QueryPipeEx(h, alt, index, &mut pipe) } == 0 {
            return Err("endpoint descriptor");
        }
        Ok(pipe)
    }
    fn describe(&self, vid: u16, pid: u16) -> Result<(UsbDeviceDesc, u16, u16)> {
        let mut dev = USB_DEVICE_DESCRIPTOR::default();
        let mut cfg = USB_CONFIGURATION_DESCRIPTOR::default();
        let mut n = 0;
        // Packed USB descriptors consist solely of integer fields.
        let ok = unsafe {
            WinUsb_GetDescriptor(
                self.main,
                USB_DEVICE_DESCRIPTOR_TYPE as u8,
                0,
                0,
                (&raw mut dev).cast(),
                size_of::<USB_DEVICE_DESCRIPTOR>() as u32,
                &mut n,
            )
        };
        if ok == 0
            || n as usize != size_of::<USB_DEVICE_DESCRIPTOR>()
            || dev.bLength as u32 != n
            || dev.bDescriptorType != USB_DEVICE_DESCRIPTOR_TYPE as u8
            || dev.idVendor != vid
            || dev.idProduct != pid
            || vid == 0
            || pid == 0
            || dev.bNumConfigurations != 1
        {
            return Err("unexpected USB device");
        }
        let ok = unsafe {
            WinUsb_GetDescriptor(
                self.main,
                USB_CONFIGURATION_DESCRIPTOR_TYPE as u8,
                0,
                0,
                (&raw mut cfg).cast(),
                size_of::<USB_CONFIGURATION_DESCRIPTOR>() as u32,
                &mut n,
            )
        };
        if ok == 0
            || n as usize != size_of::<USB_CONFIGURATION_DESCRIPTOR>()
            || cfg.bLength as u32 != n
            || cfg.bDescriptorType != USB_CONFIGURATION_DESCRIPTOR_TYPE as u8
            || cfg.bNumInterfaces != 2
            || cfg.bConfigurationValue == 0
        {
            return Err("unsupported USB configuration");
        }
        let mut speed = 0u8;
        n = 1;
        if unsafe {
            WinUsb_QueryDeviceInformation(self.main, DEVICE_SPEED, &mut n, (&raw mut speed).cast())
        } == 0
            || n != 1
        {
            return Err("USB speed unavailable");
        }
        let speed = if u32::from(speed) == HighSpeed {
            USB_SPEED_HIGH
        } else if u32::from(speed) == FullSpeed {
            USB_SPEED_FULL
        } else {
            return Err("unsupported bus speed");
        };
        let h = self.interface(0, 0)?;
        self.interface(1, 0)?;
        let (mut event, mut acl, mut out) = (0, 0, false);
        for i in 0..3 {
            let ep = self.pipe(h, 0, i)?;
            match ep.PipeId {
                0x81 if ep.PipeType == UsbdPipeTypeInterrupt => event = ep.MaximumPacketSize,
                0x82 if ep.PipeType == UsbdPipeTypeBulk => acl = ep.MaximumPacketSize,
                2 if ep.PipeType == UsbdPipeTypeBulk => out = true,
                _ => return Err("unsupported HCI endpoint"),
            }
        }
        if !out || event == 0 || acl == 0 {
            return Err("missing HCI endpoints");
        }
        let mut desc = UsbDeviceDesc {
            path: [0; 256],
            busid: [0; 32],
            busnum: 1,
            devnum: 1,
            speed,
            id_vendor: vid,
            id_product: pid,
            bcd_device: dev.bcdDevice,
            device_class: dev.bDeviceClass,
            device_subclass: dev.bDeviceSubClass,
            device_protocol: dev.bDeviceProtocol,
            configuration_value: cfg.bConfigurationValue,
            num_configurations: dev.bNumConfigurations,
            interfaces: vec![
                UsbInterfaceDesc {
                    class: 0xe0,
                    subclass: 1,
                    protocol: 1
                };
                2
            ],
        };
        desc.set_path("/traypods/1-1");
        desc.set_busid("1-1");
        Ok((desc, event, acl))
    }
}

pub struct WinUsbRadio {
    dev: Rc<Device>,
    desc: UsbDeviceDesc,
    event: Reader,
    acl: Reader,
    voice: Vec<Slot>,
    format: Option<Format>,
    touched: bool,
}
impl WinUsbRadio {
    /// # Safety
    /// The caller transfers exclusive ownership of a valid overlapped Windows
    /// file handle, including on error. It must be a separately approved
    /// device instance with a recorded, tested handback path. VID and PID
    /// are sanity checks only. Never select by VID/PID or first match alone.
    pub unsafe fn from_preopened(file: HANDLE, vid: u16, pid: u16) -> Result<Self> {
        if file.is_null() || file == INVALID_HANDLE_VALUE {
            return Err("invalid file handle");
        }
        let dev = Rc::new(Device::bind(file)?);
        let (desc, event, acl) = dev.describe(vid, pid)?;
        Ok(Self {
            event: Reader::new(&dev, 0x81, event)?,
            acl: Reader::new(&dev, 0x82, acl)?,
            dev,
            desc,
            voice: Vec::new(),
            format: None,
            touched: false,
        })
    }
    /// Borrowed handles for a single-threaded host's event wait. These stop
    /// being valid on any mutation. Do not close them or pass to other threads.
    pub fn wait_events(&self, room: Interest) -> impl Iterator<Item = HANDLE> + '_ {
        [
            room.event.then_some(&self.event.io),
            room.acl.then_some(&self.acl.io),
        ]
        .into_iter()
        .flatten()
        .chain(self.voice.iter().map(|s| &s.io))
        .filter(|io| !io.idle())
        .map(|io| io.event)
    }
    pub fn ready(&self, room: Interest) -> bool {
        (room.event && self.event.ready())
            || (room.acl && self.acl.ready())
            || self.voice.iter().any(|s| s.io.immediate())
    }
}
impl Drop for WinUsbRadio {
    fn drop(&mut self) {
        let _ = self.quiesce();
    }
}
impl UsbHciTransport for WinUsbRadio {
    fn descriptor(&self) -> UsbDeviceDesc {
        self.desc.clone()
    }
    fn control_transfer(
        &mut self,
        s: [u8; 8],
        input: bool,
        out: &[u8],
        len: usize,
    ) -> Result<Vec<u8>> {
        if len > 4096
            || input != (s[0] & 0x80 != 0)
            || out.len() != if input { 0 } else { len }
            || usize::from(u16::from_le_bytes([s[6], s[7]])) != len
        {
            return Err("invalid control size");
        }
        // Configuration is already selected by WinUSB. Never reconfigure
        // or reset an entire physical device from a virtual request.
        if let [0, 9, value, 0, 0, 0, 0, 0] = s {
            return if value == self.desc.configuration_value {
                Ok(Vec::new())
            } else {
                Err("configuration mismatch")
            };
        }
        if s[0] & 0x60 == 0x40 || (s[0] & 0x60 == 0 && matches!(s[1], 5 | 9 | 11)) {
            return Err("unsupported control");
        }
        let setup = WINUSB_SETUP_PACKET {
            RequestType: s[0],
            Request: s[1],
            Value: u16::from_le_bytes([s[2], s[3]]),
            Index: u16::from_le_bytes([s[4], s[5]]),
            Length: len as u16,
        };
        let mut buf = if input { vec![0; len] } else { out.to_vec() };
        let ptr = if len == 0 {
            null_mut()
        } else {
            buf.as_mut_ptr()
        };
        let mut io = Io::new(&self.dev)?;
        let h = if s[0] & 0x1f == 1 && s[4] == 1 {
            self.dev.voice
        } else {
            self.dev.main
        };
        // Io completes or drains on every exit before buf is released.
        unsafe {
            io.begin(|ov| WinUsb_ControlTransfer(h, setup, ptr, len as u32, null_mut(), ov))?;
        }
        let n = io.complete()?;
        if n > len || (!input && n != len) {
            return Err("short or oversized control transfer");
        }
        buf.truncate(if input { n } else { 0 });
        Ok(buf)
    }
    fn bulk_out_acl(&mut self, data: &[u8]) -> Result<()> {
        if data.len() < 4
            || data.len() > 4096
            || usize::from(u16::from_le_bytes([data[2], data[3]])) + 4 != data.len()
        {
            return Err("invalid host frame length");
        }
        let mut io = Io::new(&self.dev)?;
        unsafe {
            io.begin(|ov| {
                WinUsb_WritePipe(
                    self.dev.main,
                    2,
                    data.as_ptr(),
                    data.len() as u32,
                    null_mut(),
                    ov,
                )
            })?;
        }
        if io.complete()? != data.len() {
            return Err("short bulk write");
        }
        Ok(())
    }
    fn poll_hci_event(&mut self) -> Result<Option<Vec<u8>>> {
        self.event.poll()
    }
    fn poll_acl_in(&mut self) -> Result<Option<Vec<u8>>> {
        self.acl.poll()
    }
    fn quiesce(&mut self) -> Result<()> {
        self.event.reset();
        self.acl.reset();
        self.voice.clear();
        self.format = None;
        if self.touched {
            self.dev.select(0)?;
            self.touched = false;
        }
        if !self.dev.held.borrow().is_empty() {
            return Err("voice buffer quarantined");
        }
        Ok(())
    }
}
