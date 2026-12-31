//! Bounded Win32 strings and file handle lifetime for both storage tests and setup.
use crate::engine::{Fault, Res};
use alloc::{string::String, vec::Vec};
use windows_sys::Win32::Foundation::*;
pub(super) struct Handle(pub(super) HANDLE);
impl Handle {
    pub(super) fn new(h: HANDLE) -> Res<Self> {
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            return Err(Fault::Files);
        }
        Ok(Self(h))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub(super) fn text(s: &[u16]) -> Res<String> {
    let n = s
        .iter()
        .position(|&c| c == 0)
        .filter(|n| *n != 0)
        .ok_or(Fault::Files)?;
    String::from_utf16(&s[..n]).map_err(|_| Fault::Files)
}

// Some Windows builds return only the published OEM filename. Accept
// exactly that name or the canonical system path. Never strip an arbitrary
// path. The caller also checks the stored INF, catalog and driver bytes.
pub(super) fn published_matches(actual: &str, full: &str, name: &str) -> bool {
    actual.eq_ignore_ascii_case(full) || actual.eq_ignore_ascii_case(name)
}

// The package's selected Models entry is ude_Device, with the decorated
// install section [ude_Device.NT]. Do not accept unrelated suffixes.
pub(super) fn controller_property(actual: &str, expected: &str) -> bool {
    actual.eq_ignore_ascii_case(expected)
        || (expected == "ude_Device" && actual.eq_ignore_ascii_case("ude_Device.NT"))
}

#[cfg(test)]
mod compatibility {
    use super::*;
    #[test]
    fn published_inf_round_trip_on_26100() {
        let path = r"C:\Windows\INF\oem1.inf";
        for id in ["OEM1.inf", path, r"c:\windows\INF\OEM1.INF"] {
            assert!(published_matches(id, path, "oem1.inf"));
        }
        for id in [
            "",
            "oem01.inf",
            "oem0.inf",
            "oem1.inf ",
            r"C:\Temp\oem1.inf",
            r"..\oem1.inf",
            r"C:\Windows\inf\..\INF\oem1.inf",
        ] {
            assert!(!published_matches(id, path, "oem1.inf"));
        }
    }
    #[test]
    fn accept_only_declared_ude_section_variants() {
        assert!(controller_property("ude_Device", "ude_Device"));
        assert!(controller_property("UDE_DEVICE.nt", "ude_Device"));
        for name in [
            "ude_Device.",
            "ude_Device.NTamd64",
            "ude_Device.NT.HW",
            "ude_Device.NT.Bad",
            "ude_Device.NT ",
        ] {
            assert!(!controller_property(name, "ude_Device"));
        }
        assert!(!controller_property("ude_Device.NT", "usbip2_ude"));
        assert!(!controller_property("oem1.inf.NT", "oem1.inf"));
    }
}
