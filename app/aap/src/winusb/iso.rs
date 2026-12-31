//! One stable registered buffer per transfer. ISO IN lengths come from the
//! packet descriptors. An overlapped ISO operation can succeed with count 0.
use super::*;
use crate::voice::{FAILED, OVERFLOW};

pub(super) struct Slot {
    pub io: Io,
    token: u64,
    input: bool,
    buffer: HANDLE,
    bytes: Vec<u8>,
    descriptors: Vec<USBD_ISO_PACKET_DESCRIPTOR>,
    stride: u32,
    count: u32,
}

fn shape(speed: u32, c: Channel, t: &Transfer) -> Result<usize> {
    let slots = t.lengths.len();
    let stride = usize::from(c.bytes);
    let per_frame = match (speed, c.interval) {
        (USB_SPEED_FULL, 1) => 1,
        (USB_SPEED_HIGH, 1..=4) => 1usize << (4 - c.interval),
        _ => return Err("unsupported service interval"),
    };
    if slots == 0
        || slots > 128
        || !slots.is_multiple_of(per_frame)
        || stride == 0
        || stride > 1024
        || slots * stride > 16 * 1024
        || t.lengths.iter().any(|n| *n != c.bytes)
    {
        return Err("transfer does not end at a supported frame boundary");
    }
    let n = slots * stride;
    if t.data.len() != if t.input { 0 } else { n } {
        return Err("invalid voice payload");
    }
    Ok(n)
}

impl Slot {
    fn new(dev: &Rc<Device>, c: Channel, t: Transfer, n: usize, continued: bool) -> Result<Self> {
        let count = t.lengths.len();
        let mut v = Self {
            io: Io::new(dev)?,
            token: t.token,
            input: t.input,
            buffer: null_mut(),
            bytes: if t.input { vec![0; n] } else { t.data },
            descriptors: if t.input {
                vec![USBD_ISO_PACKET_DESCRIPTOR::default(); count]
            } else {
                Vec::new()
            },
            stride: u32::from(c.bytes),
            count: count as u32,
        };
        let endpoint = c.endpoint | if t.input { 0x80 } else { 0 };
        let mut buffer = null_mut();
        let n = n as u32;
        if unsafe {
            WinUsb_RegisterIsochBuffer(dev.voice, endpoint, v.bytes.as_mut_ptr(), n, &mut buffer)
        } == 0
            || buffer.is_null()
        {
            return Err("cannot register voice buffer");
        }
        v.buffer = buffer;
        let desc = v.descriptors.as_mut_ptr();
        // Both Vec allocations and the boxed OVERLAPPED stay put even when
        // the owner moves in the pending queue. Cancellation fences both.
        unsafe {
            v.io.begin(|ov| {
                if t.input {
                    WinUsb_ReadIsochPipeAsap(
                        buffer,
                        0,
                        n,
                        i32::from(continued),
                        count as u32,
                        desc,
                        ov,
                    )
                } else {
                    WinUsb_WriteIsochPipeAsap(buffer, 0, n, i32::from(continued), ov)
                }
            })?;
        }
        Ok(v)
    }

    fn release(&mut self) -> Result<()> {
        self.io.cancel();
        if !self.buffer.is_null() {
            let handle = core::mem::replace(&mut self.buffer, null_mut());
            if unsafe { WinUsb_UnregisterIsochBuffer(handle) } == 0 {
                // A failed unregister disables this transport. Retain this
                // allocation until AFTER the interface and file handles close.
                self.io
                    .device
                    .held
                    .borrow_mut()
                    .push(core::mem::take(&mut self.bytes));
                return Err("could not release voice buffer");
            }
        }
        Ok(())
    }
    fn finish(mut self, reported: Result<usize>) -> Result<Completion> {
        self.release()?;
        let mut v = Completion {
            token: self.token,
            status: 0,
            data: Vec::new(),
            packets: Vec::new(),
        };
        let Ok(n) = reported else {
            v.status = FAILED;
            return Ok(v);
        };
        if n > self.bytes.len() || (!self.input && n != 0 && n != self.bytes.len()) {
            v.status = FAILED;
            return Ok(v);
        }
        // WinUSB reports no byte count for successful isochronous OUT.
        // A non-zero contradictory short count is never accepted as success.
        v.packets.reserve_exact(self.count as usize);
        if self.input {
            for (i, d) in self.descriptors.iter().enumerate() {
                let offset = i as u32 * self.stride;
                let status = if d.Status != 0 {
                    FAILED
                } else if d.Length > self.stride || (d.Length != 0 && d.Offset != offset) {
                    OVERFLOW
                } else {
                    0
                };
                v.packets.push(Packet {
                    offset,
                    length: if status == 0 { d.Length } else { 0 },
                    status,
                });
            }
            v.data = core::mem::take(&mut self.bytes);
        } else {
            for i in 0..self.count {
                v.packets.push(Packet {
                    offset: i * self.stride,
                    length: self.stride,
                    status: 0,
                });
            }
        }
        Ok(v)
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        let _ = self.release();
    }
}
impl Device {
    fn voice_format(&self, alt: u8) -> Result<Format> {
        let h = self.interface(1, alt)?;
        let (mut input, mut output) = (None, None);
        for i in 0..2 {
            let ep = self.pipe(h, alt, i)?;
            if ep.PipeType != UsbdPipeTypeIsochronous
                || ep.PipeId & 0x70 != 0
                || ep.PipeId & 0x0f < 3
                || !(1..=1024).contains(&ep.MaximumBytesPerInterval)
                || !(1..=4).contains(&ep.Interval)
            {
                return Err("invalid voice endpoint");
            }
            let c = Channel {
                endpoint: ep.PipeId & 0x0f,
                bytes: ep.MaximumBytesPerInterval as u16,
                interval: ep.Interval,
            };
            if ep.PipeId & 0x80 != 0 {
                input = Some(c)
            } else {
                output = Some(c)
            }
        }
        Ok(Format {
            input: input.ok_or("no microphone pipe")?,
            output: output.ok_or("no speaker pipe")?,
        })
    }
}

impl VoiceIo for WinUsbRadio {
    fn select_alt(&mut self, alt: u8) -> Result<Option<Format>> {
        if !self.voice.is_empty() {
            return Err("voice transfers still pending");
        }
        if alt == 0 {
            if self.touched {
                self.dev.select(0)?;
                self.touched = false;
            }
            self.format = None;
            return Ok(None);
        }
        if self.format.is_some() || !self.dev.held.borrow().is_empty() {
            return Err("voice requires reset");
        }
        let shape = self.dev.voice_format(alt)?;
        self.touched = true;
        self.dev.select(alt)?;
        let actual = self.dev.voice_format(alt)?;
        if actual != shape {
            return Err("voice pipe changed");
        }
        self.format = Some(actual);
        Ok(self.format)
    }
    fn start_voice(&mut self, t: Transfer) -> Result<()> {
        if !self.dev.held.borrow().is_empty() {
            return Err("voice buffer recovery needed");
        }
        let f = self.format.ok_or("voice not selected")?;
        let c = if t.input { f.input } else { f.output };
        let n = shape(self.desc.speed, c, &t)?;
        let active = self.voice.iter().filter(|v| v.input == t.input).count();
        if active >= 8 || self.voice.iter().any(|v| v.token == t.token) {
            return Err("duplicate or full queue");
        }
        self.voice.push(Slot::new(&self.dev, c, t, n, active != 0)?);
        Ok(())
    }
    fn take_voice(&mut self) -> Result<Option<Completion>> {
        if !self.dev.held.borrow().is_empty() {
            return Err("unsafe voice state");
        }
        for (i, slot) in self.voice.iter_mut().enumerate() {
            let outcome = match slot.io.poll(0) {
                Ok(None) => continue,
                Ok(Some(n)) => Ok(n),
                Err(e) => Err(e),
            };
            return self.voice.remove(i).finish(outcome).map(Some);
        }
        Ok(None)
    }
    fn cancel_voice(&mut self, token: u64) -> Result<()> {
        if let Some(i) = self.voice.iter().position(|s| s.token == token) {
            self.voice.remove(i).release()?;
        }
        Ok(())
    }
}
