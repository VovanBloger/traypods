//! Apartment boundary. The three immutable callback objects live until process
//! exit and only post data to the UI thread. No Core Audio calls on its callbacks.
use crate::{
    battery::{self, Sample},
    com::{invoke, Object, Raw},
    os::wide,
};
use core::{
    ptr::{addr_of, null_mut},
    sync::atomic::{AtomicPtr, Ordering},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::*,
        UI::WindowsAndMessaging::{PostMessageW, WM_APP},
    },
};

pub const DEVICES: u32 = WM_APP + 11;
pub const VOLUME: u32 = WM_APP + 12;
pub const BEACON: u32 = WM_APP + 13;
static TARGET: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
pub fn bind(window: HWND) {
    TARGET.store(window, Ordering::Release)
}
fn send(id: u32, wp: usize, lp: isize) {
    let h = TARGET.load(Ordering::Acquire);
    if !h.is_null() {
        unsafe {
            PostMessageW(h, id, wp, lp);
        }
    }
}
#[repr(C)]
struct Table([Raw; 8]);
#[repr(C)]
struct Sink {
    vt: &'static Table,
    iid: GUID,
}
// SAFETY: All fields are immutable, including every function pointer.
unsafe impl Sync for Table {}
unsafe impl Sync for Sink {}
impl Sink {
    fn ptr(&'static self) -> Raw {
        addr_of!(*self).cast_mut().cast()
    }
}
fn matches(x: &GUID, y: &GUID) -> bool {
    x.data1 == y.data1 && x.data2 == y.data2 && x.data3 == y.data3 && x.data4 == y.data4
}
unsafe extern "system" fn qi(s: *const Sink, id: *const GUID, out: *mut Raw) -> i32 {
    if out.is_null() || id.is_null() {
        return E_POINTER;
    }
    *out = null_mut();
    if matches(&*id, &(*s).iid)
        || matches(
            &*id,
            &GUID::from_u128(0x00000000_0000_0000_c000_000000000046),
        )
        || matches(
            &*id,
            &GUID::from_u128(0x94ea2b94_e9cc_49e0_c0ff_ee64ca8f5b90),
        )
    {
        *out = s.cast_mut().cast();
        return 0;
    }
    E_NOINTERFACE
}
unsafe extern "system" fn retain(_: Raw) -> u32 {
    2
}
unsafe extern "system" fn release(_: Raw) -> u32 {
    1
}
unsafe extern "system" fn state(_: Raw, _: *const u16, _: u32) -> i32 {
    send(DEVICES, 0, 0);
    0
}
unsafe extern "system" fn change(_: Raw, _: *const u16) -> i32 {
    send(DEVICES, 0, 0);
    0
}
unsafe extern "system" fn default_change(_: Raw, flow: u32, role: u32, _: *const u16) -> i32 {
    if flow == 0 && role == 0 {
        send(DEVICES, 1, 0)
    }
    0
}
// PROPERTYKEY is passed by value (an indirect argument on x64).
unsafe extern "system" fn prop(_: Raw, _: *const u16, _: PROPERTYKEY) -> i32 {
    0
}
unsafe extern "system" fn volume(_: Raw, _: Raw) -> i32 {
    send(VOLUME, 0, 0);
    0
}
static DEV: Sink = Sink {
    iid: GUID::from_u128(0x7991EEC9_7E89_4D85_8390_6C703CEC60C0),
    vt: &Table([
        qi as Raw,
        retain as Raw,
        release as Raw,
        state as Raw,
        change as Raw,
        change as Raw,
        default_change as Raw,
        prop as Raw,
    ]),
};
static VOL: Sink = Sink {
    iid: GUID::from_u128(0x657804FA_D6AD_4496_8A60_352752AF4F89),
    vt: &Table([
        qi as Raw,
        retain as Raw,
        release as Raw,
        volume as Raw,
        null_mut(),
        null_mut(),
        null_mut(),
        null_mut(),
    ]),
};
static LE: Sink = Sink {
    iid: GUID::from_u128(0x90eb4eca_d465_5ea0_a61c_033c8c5ecef2),
    vt: &Table([
        qi as Raw,
        retain as Raw,
        release as Raw,
        received as Raw,
        null_mut(),
        null_mut(),
        null_mut(),
        null_mut(),
    ]),
};
static STOP: Sink = Sink {
    iid: GUID::from_u128(0x9936a4db_dc99_55c3_9e9b_bf4854bd9eab),
    vt: &Table([
        qi as Raw,
        retain as Raw,
        release as Raw,
        stopped as Raw,
        null_mut(),
        null_mut(),
        null_mut(),
        null_mut(),
    ]),
};
pub static ERROR: core::sync::atomic::AtomicI32 = core::sync::atomic::AtomicI32::new(-1);
unsafe extern "system" fn stopped(_: Raw, _: Raw, args: Raw) -> i32 {
    if args.is_null() {
        return 0;
    }
    let a = core::mem::ManuallyDrop::new(Object(args));
    let mut result = -1i32;
    if invoke!(a,6,*mut i32=>&mut result) >= 0 {
        ERROR.store(result, Ordering::Release)
    }
    0
}
pub struct AudioEvents(Object);
impl AudioEvents {
    pub fn start() -> Option<Self> {
        let e = Object::enumerator()?;
        let hr = unsafe { invoke!(e,6,Raw=>DEV.ptr()) };
        (hr >= 0).then(|| Self(e))
    }
}
impl Drop for AudioEvents {
    fn drop(&mut self) {
        unsafe {
            invoke!(self.0,7,Raw=>DEV.ptr());
        }
    }
}
impl crate::devices::Volume {
    pub fn subscribe(&self) -> bool {
        unsafe { invoke!(self.endpoint,3,Raw=>VOL.ptr()) >= 0 }
    }
    pub fn unsubscribe(&self) {
        unsafe {
            invoke!(self.endpoint,4,Raw=>VOL.ptr());
        }
    }
}

#[link(
    name = "api-ms-win-core-winrt-l1-1-0.dll",
    kind = "raw-dylib",
    modifiers = "+verbatim"
)]
extern "system" {
    fn RoInitialize(kind: u32) -> i32;
    fn RoUninitialize();
    fn RoActivateInstance(name: Raw, out: *mut Raw) -> i32;
}
#[link(
    name = "api-ms-win-core-winrt-string-l1-1-0.dll",
    kind = "raw-dylib",
    modifiers = "+verbatim"
)]
extern "system" {
    fn WindowsCreateString(s: *const u16, n: u32, out: *mut Raw) -> i32;
    fn WindowsDeleteString(s: Raw) -> i32;
}
pub struct Runtime;
impl Runtime {
    pub fn start() -> Option<Self> {
        (unsafe { RoInitialize(0) } >= 0)
            .then_some(())
            .map(|_| Self)
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
const WATCH: u128 = 0xa6ac336f_f3d3_4297_8d6c_c81ea6623f40;
const BYTE_ACCESS: u128 = 0x905a0fef_bc53_11df_8c49_001e4fc686da;
unsafe fn query(obj: &Object, id: u128) -> Option<Object> {
    let mut ptr = null_mut();
    let hr = invoke!(obj,0,*const GUID=>&GUID::from_u128(id),*mut Raw=>&mut ptr);
    Object::owned(hr, ptr)
}
unsafe fn object(obj: &Object, slot: usize) -> Option<Object> {
    let mut ptr = null_mut();
    let hr = invoke!(obj,slot,*mut Raw=>&mut ptr);
    Object::owned(hr, ptr)
}
pub struct Bluetooth {
    watch: Object,
    token: i64,
    ending: i64,
}
unsafe fn activate(class: &str, iid: u128) -> Option<Object> {
    let name = wide(class);
    let mut h = null_mut();
    let mut p = null_mut();
    if WindowsCreateString(name.as_ptr(), (name.len() - 1) as u32, &mut h) < 0 {
        return None;
    }
    let hr = RoActivateInstance(h, &mut p);
    WindowsDeleteString(h);
    query(&Object::owned(hr, p)?, iid)
}
// Restrict callback traffic in the Windows BLE stack instead of waking up
// for every nearby advertiser. Our decoder still validates the full prefix.
// IVector<BluetoothLEAdvertisementBytePattern>::Append is vtable slot 13.
unsafe fn filter_apple(watch: &Object) -> Option<()> {
    const PATTERN: u128 = 0xfbfad7f2_b9c5_4a08_bc51_502f8ef68a79;
    const WRITER: u128 = 0x64b89265_d341_4922_b38a_dd4af8808c4e;
    let ad_filter = object(watch, 15)?;
    let patterns = object(&ad_filter, 8)?;
    let entry = activate(
        "Windows.Devices.Bluetooth.Advertisement.BluetoothLEAdvertisementBytePattern",
        PATTERN,
    )?;
    let writer = activate("Windows.Storage.Streams.DataWriter", WRITER)?;
    let prefix = [0x4cu8, 0, 7, 25, 1];
    if invoke!(writer,12,u32=>prefix.len()as u32,*const u8=>prefix.as_ptr()) < 0 {
        return None;
    }
    let bytes = object(&writer, 31)?;
    if invoke!(entry,7,u8=>0xff) < 0
        || invoke!(entry,9,i16=>0) < 0
        || invoke!(entry,11,Raw=>bytes.0) < 0
    {
        return None;
    }
    (invoke!(patterns,13,Raw=>entry.0) >= 0).then_some(())
}
impl Bluetooth {
    pub fn start() -> Option<Self> {
        unsafe {
            let watch = activate(
                "Windows.Devices.Bluetooth.Advertisement.BluetoothLEAdvertisementWatcher",
                WATCH,
            )?;
            let _ = filter_apple(&watch);
            // Passive only. Never enable the adapter, pair or issue a scan request.
            if invoke!(watch,12,i32=>0) < 0 {
                return None;
            }
            let mut token = 0i64;
            if invoke!(watch,19,Raw=>LE.ptr(),*mut i64=>&mut token) < 0 {
                return None;
            }
            let mut ending = 0;
            if invoke!(watch,21,Raw=>STOP.ptr(),*mut i64=>&mut ending) < 0 {
                invoke!(watch,20,i64=>token);
                return None;
            }
            ERROR.store(-1, Ordering::Release);
            let client = Self {
                watch,
                token,
                ending,
            };
            (invoke!(client.watch, 17,) >= 0).then_some(client)
        }
    }
    pub fn running(&self) -> bool {
        self.status() == 1
    }
    pub fn status(&self) -> i32 {
        let mut status = -1i32;
        if unsafe { invoke!(self.watch,10,*mut i32=>&mut status) } < 0 {
            return -1;
        }
        status
    }
}
impl Drop for Bluetooth {
    fn drop(&mut self) {
        unsafe {
            invoke!(self.watch,20,i64=>self.token);
            invoke!(self.watch,22,i64=>self.ending);
            invoke!(self.watch, 18,);
        }
    }
}
unsafe extern "system" fn received(_: Raw, _: Raw, args: Raw) -> i32 {
    if args.is_null() || TARGET.load(Ordering::Acquire).is_null() {
        return 0;
    }
    let a = core::mem::ManuallyDrop::new(Object(args));
    let _ = read_manufacturer(&a);
    0
}
// ABI and event IID verified against Windows.Devices.winmd. Only inspect
// public Apple data. No Bluetooth addresses, names or packet logs.
unsafe fn read_manufacturer(args: &Object) -> Option<()> {
    let mut dbm = 0i16;
    if invoke!(args,6,*mut i16=>&mut dbm) < 0 || !(-78..=-1).contains(&dbm) {
        return None;
    }
    let ad = object(args, 10)?;
    let mut ptr = null_mut();
    let hr = invoke!(ad,13,u16=>76,*mut Raw=>&mut ptr);
    let view = Object::owned(hr, ptr)?;
    let mut n = 0;
    if invoke!(view,7,*mut u32=>&mut n) < 0 || n != 1 {
        return None;
    }
    let hr = invoke!(view,6,u32=>0,*mut Raw=>&mut ptr);
    let data = Object::owned(hr, ptr)?;
    let buf = object(&data, 8)?;
    let mut len = 0;
    if invoke!(buf,7,*mut u32=>&mut len) < 0 || len != 27 {
        return None;
    }
    let access = query(&buf, BYTE_ACCESS)?;
    let mut bytes: *const u8 = core::ptr::null();
    if invoke!(access,3,*mut *const u8=>&mut bytes) < 0 || bytes.is_null() {
        return None;
    }
    let sample = battery::from_public_prefix(core::slice::from_raw_parts(bytes, 27), dbm)?;
    #[cfg(test)]
    if sample.pid == 0x200a {
        // Raw battery and public lid status only, for comparing the Max variants.
        let p = core::slice::from_raw_parts(bytes, 9);
        MAX_REPORT.store(
            u32::from_le_bytes([p[5], p[6], p[7], p[8]]),
            Ordering::Relaxed,
        );
    }
    let (w, l) = pack(sample);
    send(BEACON, w, l);
    Some(())
}
fn pack(s: Sample) -> (usize, isize) {
    let w = s.pid as usize
        | ((s.level.unwrap_or(255) as usize) << 16)
        | ((s.case.unwrap_or(255) as usize) << 24)
        | ((s.open as usize) << 32)
        | ((s.color as usize) << 33);
    (w, s.rssi as isize)
}
pub fn unpack(w: usize, l: isize) -> Option<Sample> {
    let pid = w as u16;
    if pid >> 8 != 0x20 || !(-78..=-1).contains(&l) {
        return None;
    }
    let pc = |n: u8| (n <= 100 && n % 10 == 0).then_some(n);
    Some(Sample {
        pid,
        rssi: l as i16,
        open: (w >> 32) & 1 == 1,
        color: (w >> 33) as u8,
        level: pc((w >> 16) as u8),
        case: pc((w >> 24) as u8),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_summary_crosses_threads() {
        for level in [None, Some(0), Some(100)] {
            let a = Sample {
                pid: 0x200a,
                color: 0x31,
                open: true,
                level,
                case: None,
                rssi: -45,
            };
            let (w, l) = pack(a);
            assert_eq!(unpack(w, l), Some(a));
            assert_eq!(unpack(w, 1), None);
        }
    }
}

#[cfg(test)]
pub static MAX_REPORT: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
