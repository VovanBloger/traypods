//! Test-only ABI stand-in. Fake handles are never passed to Windows.
#![allow(non_snake_case, clippy::too_many_arguments)]
use super::*;
use core::{cell::RefCell, ffi::c_void};
use std::collections::{BTreeMap, VecDeque};
use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, WAIT_OBJECT_0, WAIT_TIMEOUT};

#[derive(Default)]
pub(super) struct Mock {
    pub opened: usize,
    pub freed: usize,
    pub closed: usize,
    pub events: usize,
    pub alt: u8,
    pub registered: usize,
    pub cancelled: usize,
    pub fences: usize,
    pub continued: Vec<(bool, bool)>,
    pub idle: bool,
    pub reject: bool,
    pub short: bool,
    pub fail_release: bool,
    pub fail_completion: bool,
    pub fail_select: bool,
    pub sync: bool,
    pub interval: u8,
    pub speed: u8,
    pub wrong_pipe: bool,
    pub partial_in: bool,
    pub bad_offset: bool,
    pub writes: Vec<Vec<u8>>,
    pub reads: VecDeque<(u8, Vec<u8>)>,
    buffers: BTreeMap<usize, (*mut u8, usize, u8)>,
    inflight: BTreeMap<usize, (u32, usize)>,
    events_seed: usize,
    buffer_seed: usize,
    last_error: u32,
}
std::thread_local! {static MOCK:RefCell<Mock>=RefCell::new(Mock::default());}
pub(super) fn state<T>(f: impl FnOnce(&mut Mock) -> T) -> T {
    MOCK.with(|m| f(&mut m.borrow_mut()))
}
pub(super) fn fresh() {
    state(|s| {
        *s = Mock {
            interval: 1,
            speed: FullSpeed as u8,
            ..Default::default()
        }
    });
}
pub(super) fn handle(v: usize) -> HANDLE {
    core::ptr::without_provenance_mut(v)
}
pub(super) fn check_released() {
    state(|s| {
        assert_eq!(
            (
                s.closed,
                s.events,
                s.registered,
                s.inflight.len(),
                s.buffers.len()
            ),
            (1, 0, 0, 0, 0)
        );
        assert_eq!(s.opened, s.freed);
    })
}
pub(super) unsafe fn WinUsb_Initialize(file: HANDLE, out: *mut HANDLE) -> i32 {
    assert_eq!(file, handle(1));
    unsafe {
        *out = handle(2);
    }
    state(|s| s.opened += 1);
    1
}
pub(super) unsafe fn WinUsb_Free(h: HANDLE) -> i32 {
    state(|s| {
        assert!(s.inflight.is_empty());
        assert_eq!(s.events, 0);
        assert_eq!(h, handle(3 - s.freed));
        s.freed += 1;
        if s.fail_release {
            // Failed unregistration keeps storage alive until device closure.
            for (p, _, _) in s.buffers.values() {
                unsafe {
                    core::ptr::read_volatile(*p);
                }
            }
            s.buffers.clear();
            s.registered = 0;
        }
    });
    1
}
pub(super) unsafe fn WinUsb_GetAssociatedInterface(h: HANDLE, index: u8, out: *mut HANDLE) -> i32 {
    assert_eq!((h, index), (handle(2), 0));
    unsafe {
        *out = handle(3);
    }
    state(|s| s.opened += 1);
    1
}
pub(super) unsafe fn WinUsb_GetCurrentAlternateSetting(h: HANDLE, out: *mut u8) -> i32 {
    assert_eq!(h, handle(3));
    unsafe {
        *out = state(|s| s.alt);
    }
    1
}
pub(super) unsafe fn WinUsb_SetCurrentAlternateSetting(h: HANDLE, alt: u8) -> i32 {
    assert_eq!(h, handle(3));
    state(|s| {
        assert!(s.buffers.is_empty() || s.fail_release);
        if s.fail_select {
            return 0;
        };
        s.alt = alt;
        1
    })
}
pub(super) unsafe fn WinUsb_QueryInterfaceSettings(
    h: HANDLE,
    alt: u8,
    out: *mut USB_INTERFACE_DESCRIPTOR,
) -> i32 {
    let voice = h == handle(3);
    if alt > 5 {
        return 0;
    }
    unsafe {
        out.write(USB_INTERFACE_DESCRIPTOR {
            bInterfaceNumber: u8::from(voice),
            bAlternateSetting: alt,
            bNumEndpoints: if voice { 2 } else { 3 },
            bInterfaceClass: 0xe0,
            bInterfaceSubClass: 1,
            bInterfaceProtocol: 1,
            ..Default::default()
        });
    }
    1
}
pub(super) unsafe fn WinUsb_QueryPipeEx(
    h: HANDLE,
    alt: u8,
    i: u8,
    out: *mut WINUSB_PIPE_INFORMATION_EX,
) -> i32 {
    let voice = h == handle(3);
    let mut pipe = WINUSB_PIPE_INFORMATION_EX::default();
    if voice {
        pipe.PipeType = UsbdPipeTypeIsochronous;
        pipe.PipeId = if i == 0 { 0x83 } else { 3 };
        pipe.MaximumBytesPerInterval = [0, 9, 17, 25, 33, 49][alt as usize];
        pipe.Interval = state(|s| s.interval);
    } else {
        pipe.PipeType = if i == 0 {
            UsbdPipeTypeInterrupt
        } else {
            UsbdPipeTypeBulk
        };
        pipe.PipeId = if state(|s| s.wrong_pipe) {
            0x85
        } else {
            [0x81, 0x82, 2][i as usize]
        };
        pipe.MaximumPacketSize = 64;
    }
    unsafe {
        out.write(pipe);
    }
    1
}
pub(super) unsafe fn WinUsb_QueryDeviceInformation(
    h: HANDLE,
    ty: u32,
    n: *mut u32,
    buf: *mut c_void,
) -> i32 {
    assert_eq!((h, ty), (handle(2), DEVICE_SPEED));
    assert_eq!(unsafe { *n }, 1);
    unsafe {
        *buf.cast::<u8>() = state(|s| s.speed);
    }
    1
}
pub(super) unsafe fn WinUsb_GetDescriptor(
    h: HANDLE,
    ty: u8,
    _index: u8,
    _language: u16,
    out: *mut u8,
    n: u32,
    count: *mut u32,
) -> i32 {
    assert_eq!(h, handle(2));
    if u32::from(ty) == USB_DEVICE_DESCRIPTOR_TYPE {
        assert_eq!(n as usize, size_of::<USB_DEVICE_DESCRIPTOR>());
        unsafe {
            out.cast::<USB_DEVICE_DESCRIPTOR>()
                .write_unaligned(USB_DEVICE_DESCRIPTOR {
                    bLength: n as u8,
                    bDescriptorType: ty,
                    bNumConfigurations: 1,
                    idVendor: 0x1234,
                    idProduct: 0x7001,
                    bDeviceClass: 0xe0,
                    bDeviceSubClass: 1,
                    bDeviceProtocol: 1,
                    ..Default::default()
                });
        }
    } else {
        assert_eq!(n as usize, size_of::<USB_CONFIGURATION_DESCRIPTOR>());
        unsafe {
            out.cast::<USB_CONFIGURATION_DESCRIPTOR>().write_unaligned(
                USB_CONFIGURATION_DESCRIPTOR {
                    bLength: n as u8,
                    bDescriptorType: ty,
                    bNumInterfaces: 2,
                    bConfigurationValue: 1,
                    ..Default::default()
                },
            );
        }
    }
    unsafe {
        *count = n;
    }
    1
}
pub(super) unsafe fn CreateEventW(
    _: *const c_void,
    manual: i32,
    initial: i32,
    name: *const u16,
) -> HANDLE {
    assert_eq!((manual, initial, name), (1, 0, null()));
    state(|s| {
        s.events += 1;
        s.events_seed += 1;
        handle(100 + s.events_seed)
    })
}
pub(super) unsafe fn ResetEvent(h: HANDLE) -> i32 {
    assert!(h as usize > 100);
    1
}
pub(super) unsafe fn CloseHandle(h: HANDLE) -> i32 {
    state(|s| {
        if h == handle(1) {
            assert_eq!(s.freed, 2);
            s.closed += 1;
        } else {
            s.events -= 1;
        }
    });
    1
}
pub(super) unsafe fn WaitForSingleObject(h: HANDLE, _ms: u32) -> u32 {
    assert!(h as usize > 100);
    state(|s| if s.idle { WAIT_TIMEOUT } else { WAIT_OBJECT_0 })
}
pub(super) unsafe fn GetLastError() -> u32 {
    state(|s| s.last_error)
}
fn submit(ov: *const OVERLAPPED, n: u32, buffer: usize) -> i32 {
    state(|s| {
        if s.reject {
            s.last_error = 1;
            return 0;
        }
        s.last_error = ERROR_IO_PENDING;
        assert!(s.inflight.insert(ov as usize, (n, buffer)).is_none());
        i32::from(s.sync)
    })
}
pub(super) unsafe fn CancelIoEx(file: HANDLE, ov: *const OVERLAPPED) -> i32 {
    assert_eq!(file, handle(1));
    state(|s| {
        assert!(s.inflight.contains_key(&(ov as usize)));
        s.cancelled += 1;
    });
    1
}
pub(super) unsafe fn WinUsb_GetOverlappedResult(
    h: HANDLE,
    ov: *const OVERLAPPED,
    n: *mut u32,
    wait: i32,
) -> i32 {
    assert_eq!(h, handle(2));
    state(|s| {
        let (size, _) = s
            .inflight
            .remove(&(ov as usize))
            .expect("double completion");
        if wait != 0 {
            s.fences += 1;
        }
        unsafe {
            *n = size;
        }
        s.last_error = if s.fail_completion { 1 } else { 0 };
        i32::from(!s.fail_completion)
    })
}
pub(super) unsafe fn WinUsb_ControlTransfer(
    h: HANDLE,
    setup: WINUSB_SETUP_PACKET,
    p: *mut u8,
    n: u32,
    _len: *mut u32,
    ov: *const OVERLAPPED,
) -> i32 {
    assert!(h == handle(2) || h == handle(3));
    if setup.RequestType & 128 != 0 && n > 0 {
        unsafe {
            p.write_bytes(0x19, n as usize);
        }
    }
    submit(ov, n, 0)
}
pub(super) unsafe fn WinUsb_ReadPipe(
    h: HANDLE,
    ep: u8,
    p: *mut u8,
    n: u32,
    _len: *mut u32,
    ov: *const OVERLAPPED,
) -> i32 {
    assert_eq!(h, handle(2));
    let bytes = state(|s| s.reads.pop_front());
    let count = if let Some((pipe, bytes)) = bytes {
        assert_eq!(ep, pipe);
        assert!(bytes.len() <= n as usize);
        unsafe {
            p.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        }
        bytes.len() as u32
    } else {
        0
    };
    submit(ov, count, 0)
}
pub(super) unsafe fn WinUsb_WritePipe(
    h: HANDLE,
    ep: u8,
    p: *const u8,
    n: u32,
    _len: *mut u32,
    ov: *const OVERLAPPED,
) -> i32 {
    assert_eq!((h, ep), (handle(2), 2));
    let bytes = unsafe { core::slice::from_raw_parts(p, n as usize) };
    state(|s| s.writes.push(bytes.to_vec()));
    submit(ov, n - u32::from(state(|s| s.short)), 0)
}
pub(super) unsafe fn WinUsb_RegisterIsochBuffer(
    h: HANDLE,
    ep: u8,
    p: *mut u8,
    n: u32,
    out: *mut HANDLE,
) -> i32 {
    assert_eq!(h, handle(3));
    state(|s| {
        s.buffer_seed += 1;
        s.registered += 1;
        let id = s.buffer_seed;
        s.buffers.insert(id, (p, n as usize, ep));
        unsafe {
            *out = handle(id);
        }
    });
    1
}
pub(super) unsafe fn WinUsb_UnregisterIsochBuffer(b: *const c_void) -> i32 {
    state(|s| {
        assert!(
            !s.inflight.values().any(|(_, i)| *i == b as usize),
            "released before fence"
        );
        if s.fail_release {
            return 0;
        }
        s.buffers.remove(&(b as usize)).expect("double unregister");
        s.registered -= 1;
        1
    })
}
pub(super) unsafe fn WinUsb_ReadIsochPipeAsap(
    b: *const c_void,
    off: u32,
    n: u32,
    cont: i32,
    k: u32,
    out: *mut USBD_ISO_PACKET_DESCRIPTOR,
    ov: *const OVERLAPPED,
) -> i32 {
    state(|s| {
        let (p, cap, ep) = s.buffers[&(b as usize)];
        assert_eq!((ep, cap, off), (0x83, n as usize, 0));
        let stride = n / k;
        s.continued.push((true, cont != 0));
        for i in 0..k {
            let at = i * stride;
            let mut d = USBD_ISO_PACKET_DESCRIPTOR {
                Offset: at,
                Length: stride,
                Status: 0,
            };
            if s.partial_in && i == 0 {
                d.Length -= 1;
            }
            if s.partial_in && i == 1 {
                d.Status = -1;
            }
            if s.bad_offset && i == k - 1 {
                d.Offset = u32::MAX;
            }
            unsafe {
                p.add(at as usize).write_bytes(i as u8 + 1, stride as usize);
                out.add(i as usize).write_unaligned(d);
            }
        }
    });
    submit(ov, 0, b as usize)
}
pub(super) unsafe fn WinUsb_WriteIsochPipeAsap(
    b: *const c_void,
    off: u32,
    n: u32,
    cont: i32,
    ov: *const OVERLAPPED,
) -> i32 {
    let count = state(|s| {
        let (p, cap, ep) = s.buffers[&(b as usize)];
        assert_eq!((ep, cap, off), (3, n as usize, 0));
        s.writes
            .push(unsafe { core::slice::from_raw_parts(p, cap) }.to_vec());
        s.continued.push((false, cont != 0));
        if s.short {
            n - 1
        } else {
            0
        }
    });
    submit(ov, count, b as usize)
}
