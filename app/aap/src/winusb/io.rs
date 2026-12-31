//! Every pending OVERLAPPED, event and data allocation outlives cancellation.
use super::*;
use alloc::boxed::Box;
use core::cell::UnsafeCell;
use windows_sys::Win32::Foundation::{
    ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, WAIT_OBJECT_0, WAIT_TIMEOUT,
};

pub(super) struct Io {
    pub device: Rc<Device>,
    pub event: HANDLE,
    ov: Box<UnsafeCell<OVERLAPPED>>,
    waiting: bool,
    immediate: bool,
}

impl Io {
    pub fn new(device: &Rc<Device>) -> Result<Self> {
        // A manual-reset event belongs to this operation alone.
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return Err("I/O event unavailable");
        }
        Ok(Self {
            device: device.clone(),
            event,
            ov: Box::new(UnsafeCell::new(OVERLAPPED::default())),
            waiting: false,
            immediate: false,
        })
    }
    /// The caller owns every supplied buffer until poll or cancel completes.
    /// No buffer or OVERLAPPED is on the stack while the kernel can access it.
    pub unsafe fn begin(&mut self, f: impl FnOnce(*mut OVERLAPPED) -> i32) -> Result<()> {
        if self.waiting {
            return Err("duplicate I/O");
        }
        if unsafe { ResetEvent(self.event) } == 0 {
            return Err("I/O reset failed");
        }
        let raw = self.ov.get();
        unsafe {
            raw.write(OVERLAPPED {
                hEvent: self.event,
                ..Default::default()
            });
        }
        self.immediate = f(raw) != 0;
        if !self.immediate && unsafe { GetLastError() } != ERROR_IO_PENDING {
            return Err("submission refused");
        }
        self.waiting = true;
        Ok(())
    }
    pub fn idle(&self) -> bool {
        !self.waiting
    }
    pub fn immediate(&self) -> bool {
        self.waiting && self.immediate
    }

    pub fn poll(&mut self, timeout: u32) -> Result<Option<usize>> {
        if !self.waiting {
            return Err("no active I/O");
        }
        if !self.immediate {
            match unsafe { WaitForSingleObject(self.event, timeout) } {
                WAIT_OBJECT_0 => {}
                WAIT_TIMEOUT => return Ok(None),
                _ => {
                    self.cancel();
                    return Err("I/O wait failed");
                }
            }
        }
        let mut n = 0;
        // Even for an associated voice interface, WinUSB needs the handle
        // returned by WinUsb_Initialize here.
        let ok = unsafe { WinUsb_GetOverlappedResult(self.device.main, self.ov.get(), &mut n, 0) };
        if ok == 0 && unsafe { GetLastError() } == ERROR_IO_INCOMPLETE {
            return Ok(None);
        }
        self.waiting = false;
        if ok == 0 {
            return Err("transfer failed");
        }
        Ok(Some(n as usize))
    }
    pub fn cancel(&mut self) {
        if !self.waiting {
            return;
        }
        // A failed CancelIoEx also covers a race with normal completion.
        // The completion fence, not the CancelIoEx return value, releases
        // the pointers. The independent supervisor owns any worker timeout.
        unsafe {
            CancelIoEx(self.device.file, self.ov.get());
            let mut n = 0;
            WinUsb_GetOverlappedResult(self.device.main, self.ov.get(), &mut n, 1);
        }
        self.waiting = false;
    }
    pub fn complete(&mut self) -> Result<usize> {
        match self.poll(300)? {
            Some(n) => Ok(n),
            None => {
                self.cancel();
                Err("USB transfer deadline")
            }
        }
    }
}
impl Drop for Io {
    fn drop(&mut self) {
        self.cancel();
        unsafe {
            CloseHandle(self.event);
        }
    }
}

/// Bulk IN and interrupt IN can have different endpoint packet sizes. One
/// USB read may split or join HCI packets. Keep complete frames separate.
pub(super) struct Reader {
    pub io: Io, // first dropped, before any buffers
    pipe: u8,
    stage: Vec<u8>,
    bytes: Vec<u8>,
}
impl Reader {
    pub fn new(d: &Rc<Device>, pipe: u8, mps: u16) -> Result<Self> {
        if !(1..=1024).contains(&mps) {
            return Err("invalid endpoint size");
        }
        Ok(Self {
            io: Io::new(d)?,
            pipe,
            stage: vec![0; mps as usize],
            bytes: Vec::new(),
        })
    }
    fn arm(&mut self) -> Result<()> {
        if self.io.idle() {
            let iface = self.io.device.main;
            let n = self.stage.len() as u32;
            let buf = self.stage.as_mut_ptr();
            let pipe = self.pipe;
            // The Vec is never resized. Io is cancelled before the Vec drops.
            unsafe {
                self.io
                    .begin(|ov| WinUsb_ReadPipe(iface, pipe, buf, n, null_mut(), ov))?;
            }
        }
        Ok(())
    }
    fn packet_len(&self) -> Result<Option<usize>> {
        let n = match (self.pipe, self.bytes.as_slice()) {
            (0x81, [_, len, ..]) => 2 + usize::from(*len),
            (0x82, [_, _, lo, hi, ..]) => 4 + usize::from(u16::from_le_bytes([*lo, *hi])),
            _ => return Ok(None),
        };
        if n > 4100 {
            return Err("oversized HCI frame");
        }
        Ok((self.bytes.len() >= n).then_some(n))
    }
    pub fn ready(&self) -> bool {
        self.io.idle() || self.io.immediate() || self.packet_len() != Ok(None)
    }
    pub fn poll(&mut self) -> Result<Option<Vec<u8>>> {
        self.arm()?;
        for _ in 0..64 {
            if let Some(n) = self.packet_len()? {
                return Ok(Some(self.bytes.drain(..n).collect()));
            }
            let Some(n) = self.io.poll(0)? else {
                return Ok(None);
            };
            if n > self.stage.len() {
                return Err("USB read overflow");
            }
            self.bytes.extend_from_slice(&self.stage[..n]);
            self.arm()?;
            if n == 0 {
                break;
            }
        }
        Ok(None)
    }
    pub fn reset(&mut self) {
        self.io.cancel();
        self.bytes.clear();
    }
}
