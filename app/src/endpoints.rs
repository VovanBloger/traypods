//! Generic render endpoint access. The public build never compiles the local bindings.
use crate::com::{invoke, Object, Raw};
use crate::os::{text, wide};
use alloc::{string::String, vec::Vec};
use core::ptr::{null, null_mut};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::*,
        System::{Com::*, Registry::*},
    },
};
const STEREO: &str = r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}";

pub trait Endpoint {
    fn active(&self, id: &str) -> bool;
    fn defaults(&self) -> Option<[String; 3]>;
    fn set(&self, id: &str, role: usize) -> bool;
}
pub(crate) fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
pub fn choose(api: &impl Endpoint, target: &str) -> bool {
    if !api.active(target) {
        return false;
    }
    let Some(old) = api.defaults() else {
        return false;
    };
    // Keep an independently selected communications device.
    let n = if same(&old[2], &old[0]) { 3 } else { 2 };
    let apply = || -> Option<()> {
        for i in 0..n {
            let actual = api.defaults()?;
            if same(&actual[i], target) {
                continue;
            }
            if !same(&actual[i], &old[i]) || !api.active(target) {
                return None;
            }
            if !api.set(target, i) {
                return None;
            }
        }
        let after = api.defaults()?;
        (api.active(target) && after[..n].iter().all(|x| same(x, target))).then_some(())
    };
    if apply().is_some() {
        return true;
    }
    // Windows can change the multimedia role together with console. Roll
    // back either role, but only if it still points at our attempted target.
    for i in 0..n {
        if !same(&old[i], target)
            && api.active(&old[i])
            && api.defaults().is_some_and(|v| same(&v[i], target))
        {
            api.set(&old[i], i);
        }
    }
    false
}
pub struct Apartment;
impl Apartment {
    pub fn enter() -> Option<Self> {
        unsafe {
            (CoInitializeEx(
                null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            ) >= 0)
                .then(|| Self)
        }
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

impl Object {
    fn create(clsid: u128, iid: u128) -> Option<Self> {
        let mut obj = null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &GUID::from_u128(clsid),
                null_mut(),
                CLSCTX_INPROC_SERVER,
                &GUID::from_u128(iid),
                &mut obj,
            )
        };
        Self::owned(hr, obj)
    }
    pub(crate) fn enumerator() -> Option<Self> {
        Self::create(
            0xBCDE0395_E52F_467C_8E3D_C4579291692E,
            0xA95664D2_9614_4F35_A746_DE8DB63617E6,
        )
    }
    pub(crate) fn get(&self, id: &str) -> Option<Self> {
        let mut o = null_mut();
        let hr = unsafe { invoke!(self,5,*const u16=>wide(id).as_ptr(),*mut Raw=>&mut o) };
        Self::owned(hr, o)
    }
    pub(crate) fn activate(&self, iid: u128) -> Option<Self> {
        let mut o = null_mut();
        let hr = unsafe {
            invoke!(self,3,*const GUID=>&GUID::from_u128(iid),u32=>CLSCTX_ALL,Raw=>null_mut(),*mut Raw=>&mut o)
        };
        Self::owned(hr, o)
    }
    pub(crate) fn name(&self, slot: usize) -> Option<String> {
        let mut out: *mut u16 = null_mut();
        unsafe {
            if invoke!(self,slot,*mut *mut u16=>&mut out) < 0 || out.is_null() {
                return None;
            }
            let mut len = 0;
            while len < 32768 && *out.add(len) != 0 {
                len += 1
            }
            let id = text(core::slice::from_raw_parts(out, len));
            CoTaskMemFree(out.cast());
            (!id.is_empty() && len < 32768).then_some(id)
        }
    }
    fn role(&self, role: u32) -> Option<String> {
        let mut o = null_mut();
        let hr = unsafe { invoke!(self,4,u32=>0,u32=>role,*mut Raw=>&mut o) };
        Self::owned(hr, o)?.name(5)
    }
}

pub(crate) fn property(id: &str, property: &str, ty: u32) -> Option<Vec<u16>> {
    let (_, dev) = id.rsplit_once(".{")?;
    if dev.len() != 37
        || !dev.ends_with('}')
        || !dev[..dev.len() - 1]
            .bytes()
            .all(|c| c.is_ascii_hexdigit() || c == b'-')
    {
        return None;
    }
    let branch = format!(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render\{{{}\Properties",
        dev
    );
    let mut buf = vec![0u16; 2048];
    let mut bytes = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(&branch).as_ptr(),
            wide(property).as_ptr(),
            ty,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if rc != ERROR_SUCCESS || bytes % 2 != 0 {
        return None;
    }
    buf.truncate(bytes as usize / 2);
    Some(buf)
}
pub(crate) fn stereo(node: &str) -> bool {
    node.as_bytes()
        .windows(STEREO.len())
        .any(|part| part.eq_ignore_ascii_case(STEREO.as_bytes()))
}
pub struct System;
impl Endpoint for System {
    fn active(&self, id: &str) -> bool {
        let Some(dev) = Object::enumerator().and_then(|e| e.get(id)) else {
            return false;
        };
        let mut state = 0u32;
        unsafe { invoke!(dev,6,*mut u32=>&mut state) >= 0 && state == 1 }
    }
    fn defaults(&self) -> Option<[String; 3]> {
        let e = Object::enumerator()?;
        Some([e.role(0)?, e.role(1)?, e.role(2)?])
    }
    fn set(&self, id: &str, role: usize) -> bool {
        let Some(policy) = Object::create(
            0x870AF99C_171D_4F9E_AF0D_E63DF40C2BC9,
            0xF8679F50_850A_41CF_9C72_430F290290C8,
        ) else {
            return false;
        };
        unsafe { invoke!(policy,13,*const u16=>wide(id).as_ptr(),u32=>role as u32) >= 0 }
    }
}
pub fn current() -> Option<String> {
    Object::enumerator()?.role(0)
}
#[repr(C)]
struct KsProperty {
    set: GUID,
    id: u32,
    flags: u32,
}
/// One connection request for an installed Bluetooth stereo *render* endpoint.
pub(crate) fn reconnect_output(target: &str, inspect_only: bool) -> bool {
    request_output(target, inspect_only, true)
}
/// Tear down the test connection only if it was previously disconnected.
#[cfg(test)]
#[allow(dead_code)]
pub(crate) fn end_test_connection(target: &str) -> bool {
    request_output(target, false, false)
}
fn request_output(target: &str, inspect_only: bool, connect: bool) -> bool {
    if !target.starts_with("{0.0.0.00000000}.{")
        || !property(
            target,
            "{b3f8fa53-0004-438e-9003-51a46e139bfc},2",
            RRF_RT_REG_SZ,
        )
        .is_some_and(|v| stereo(&text(&v)))
    {
        return false;
    }
    let probe = || -> Option<bool> {
        let e = Object::enumerator()?;
        let topology = e
            .get(target)?
            .activate(0x2A07407E_6497_4A18_9787_32F79BD0D98F)?;
        let mut count = 0;
        unsafe {
            if invoke!(topology,3,*mut u32=>&mut count) < 0 || count != 1 {
                return None;
            }
            let mut ptr = null_mut();
            let hr = invoke!(topology,4,u32=>0,*mut Raw=>&mut ptr);
            let connector = Object::owned(hr, ptr)?;
            let id = connector.name(10)?;
            let control = e
                .get(&id)?
                .activate(0x28F54685_06FD_11D2_B27A_00A0C9223196)?;
            if inspect_only || System.active(target) == connect {
                return Some(true);
            }
            let req = KsProperty {
                set: GUID::from_u128(0x7FA06C40_B8F6_4C7E_8556_E8C33A12E54D),
                id: if connect { 0 } else { 1 },
                flags: 1,
            };
            let mut written = 0;
            Some(
                invoke!(control,3,*const KsProperty=>&req,u32=>crate::os::bytes::<KsProperty>(),Raw=>null_mut(),u32=>0,*mut u32=>&mut written)
                    >= 0,
            )
        }
    };
    probe().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::{Cell, RefCell};
    struct Fake {
        roles: RefCell<[String; 3]>,
        count: Cell<usize>,
        fail: usize,
        external: bool,
    }
    impl Fake {
        fn new() -> Self {
            Self {
                roles: RefCell::new(["usb".into(), "usb".into(), "comm".into()]),
                count: Cell::new(0),
                fail: 99,
                external: false,
            }
        }
    }
    impl Endpoint for Fake {
        fn active(&self, id: &str) -> bool {
            id != "offline"
        }
        fn defaults(&self) -> Option<[String; 3]> {
            Some(self.roles.borrow().clone())
        }
        fn set(&self, id: &str, role: usize) -> bool {
            self.count.set(self.count.get() + 1);
            if role == self.fail {
                if self.external {
                    self.roles.borrow_mut()[0] = "changed".into()
                }
                return false;
            }
            self.roles.borrow_mut()[role] = id.into();
            true
        }
    }
    #[test]
    fn refuse_hands_free() {
        assert!(!stereo("BTHHFENUM\\HF"));
        assert!(stereo(&STEREO.to_ascii_lowercase()));
        assert!(!stereo("Realtek Digital Output"))
    }
    #[test]
    fn choice_and_calls() {
        let f = Fake::new();
        assert!(choose(&f, "a2dp"));
        assert_eq!(*f.roles.borrow(), ["a2dp", "a2dp", "comm"]);
        assert!(choose(&f, "a2dp"));
        assert_eq!(f.count.get(), 2);
        f.roles.borrow_mut()[2] = "a2dp".into();
        assert!(choose(&f, "usb"));
        assert_eq!(*f.roles.borrow(), ["usb", "usb", "usb"]);
        assert!(!choose(&f, "offline"));
        assert_eq!(f.count.get(), 5);
    }
    #[test]
    fn rollback_respects_user() {
        for ext in [false, true] {
            let f = Fake {
                fail: 1,
                external: ext,
                ..Fake::new()
            };
            assert!(!choose(&f, "mini"));
            assert_eq!(
                *f.roles.borrow(),
                [if ext { "changed" } else { "usb" }, "usb", "comm"]
            );
        }
    }
    #[test]
    fn rollback_after_linked_multimedia_change() {
        struct Coupled(RefCell<[String; 3]>);
        impl Endpoint for Coupled {
            fn active(&self, _: &str) -> bool {
                true
            }
            fn defaults(&self) -> Option<[String; 3]> {
                Some(self.0.borrow().clone())
            }
            fn set(&self, id: &str, role: usize) -> bool {
                if role == 2 {
                    return false;
                }
                let mut d = self.0.borrow_mut();
                d[role] = id.into();
                if role == 0 && id == "mini" {
                    d[1] = id.into()
                }
                true
            }
        }
        let before: [String; 3] = ["usb".into(), "video".into(), "usb".into()];
        let api = Coupled(RefCell::new(before.clone()));
        assert!(!choose(&api, "mini"));
        assert_eq!(*api.0.borrow(), before);
    }
}
