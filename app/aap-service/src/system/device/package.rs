//! Resolve a driver-list candidate back to its published INF. Opening
//! arbitrary filesystem paths supplied by a menu or a client is not allowed.
use super::*;
use core::ffi::c_void;
pub(super) fn system_inf(base: &str) -> Result<Vec<u16>> {
    use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
    let mut dir = [0u16; 260];
    let count = unsafe { GetSystemWindowsDirectoryW(dir.as_mut_ptr(), dir.len() as u32) } as usize;
    if count < 3 || count >= dir.len() {
        return Err("Windows directory");
    }
    let mut full = dir[..count].to_vec();
    full.extend(os::wide(&format!(r"\INF\{base}")));
    Ok(full)
}

#[cfg(feature = "setup-inventory")]
pub(super) fn inbox_version() -> Result<u64> {
    let path = system_inf("winusb.inf")?;
    let raw = unsafe { SetupOpenInfFileW(path.as_ptr(), null(), INF_STYLE_WIN4, null_mut()) };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err("inbox INF unavailable");
    }
    let inf = Inf(raw);
    let line = inf
        .first("Version", "DriverVer")
        .ok_or("no inbox driver version")?;
    let mut buf = [0u16; 64];
    if unsafe { SetupGetFieldCount(&line) } != 2
        || unsafe { SetupGetStringFieldW(&line, 2, buf.as_mut_ptr(), buf.len() as u32, null_mut()) }
            == 0
    {
        return Err("bad inbox driver version");
    }
    identity::version(&string(&buf)?)
}
struct Inf(*mut c_void);
impl Drop for Inf {
    fn drop(&mut self) {
        unsafe { SetupCloseInfFile(self.0) }
    }
}
impl Inf {
    fn first(&self, section: &str, key: &str) -> Option<INFCONTEXT> {
        let mut line = INFCONTEXT::default();
        (unsafe {
            SetupFindFirstLineW(
                self.0,
                os::wide(section).as_ptr(),
                os::wide(key).as_ptr(),
                &mut line,
            )
        } != 0)
            .then_some(line)
    }
    fn has(&self, section: &str, key: &str, wanted: &str) -> bool {
        self.first(section, key).is_some_and(|line| {
            let mut value = [0u16; 256];
            (1..=unsafe { SetupGetFieldCount(&line) }.min(32)).any(|i| {
                (unsafe {
                    SetupGetStringFieldW(
                        &line,
                        i,
                        value.as_mut_ptr(),
                        value.len() as u32,
                        null_mut(),
                    ) != 0
                }) && string(&value).is_ok_and(|s| s.eq_ignore_ascii_case(wanted))
            })
        })
    }
    fn bridge(&self, base: &str) -> Result<()> {
        let mut buf = [0u16; 256];
        ok(
            unsafe {
                SetupDiGetActualSectionToInstallW(
                    self.0,
                    os::wide(base).as_ptr(),
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    null_mut(),
                    null_mut(),
                )
            },
            "bridge section",
        )?;
        let sec = string(&buf)?;
        let services = format!("{sec}.Services");
        // Restrict provisioning to the standard Microsoft WinUSB template.
        // A vendor installer, custom service or coinstaller is not a bridge.
        if !self.has(&sec, "Include", "winusb.inf")
            || !self.has(&sec, "Needs", "WINUSB.NT")
            || !self.has(&services, "Include", "winusb.inf")
            || !self.has(&services, "Needs", "WINUSB.NT.Services")
            || self.first(&services, "AddService").is_some()
            || self
                .first(&format!("{sec}.CoInstallers"), "AddReg")
                .is_some()
        {
            return Err("not the prepared WinUSB template");
        }
        Ok(())
    }
}
pub(super) fn matches(path: &[u16], driver: &Driver) -> Result<bool> {
    let text = string(path)?;
    if text.starts_with(r"\\") || !text.is_ascii() || text.as_bytes().get(1..3) != Some(br":\") {
        return Err("nonlocal driver candidate");
    }
    let mut from = [0u16; 1024];
    let mut published = [0u16; 1024];
    ok(
        unsafe {
            SetupGetInfDriverStoreLocationW(
                path.as_ptr(),
                null(),
                null(),
                from.as_mut_ptr(),
                from.len() as u32,
                null_mut(),
            )
        },
        "unpublished package",
    )?;
    ok(
        unsafe {
            SetupGetInfPublishedNameW(
                from.as_ptr(),
                published.as_mut_ptr(),
                published.len() as u32,
                null_mut(),
            )
        },
        "published INF",
    )?;
    let name = string(&published)?;
    let system = system_inf(&driver.inf)?;
    if !name.eq_ignore_ascii_case(&driver.inf) && !name.eq_ignore_ascii_case(&string(&system)?) {
        return Ok(false);
    }
    let mut expected_store = [0u16; 1024];
    ok(
        unsafe {
            SetupGetInfDriverStoreLocationW(
                system.as_ptr(),
                null(),
                null(),
                expected_store.as_mut_ptr(),
                expected_store.len() as u32,
                null_mut(),
            )
        },
        "system INF not staged",
    )?;
    if !identity::published_match(
        &name,
        &driver.inf,
        &string(&system)?,
        &text,
        &string(&from)?,
        &string(&expected_store)?,
    ) {
        return Ok(false);
    }
    if driver.inf == "winusb.inf" {
        if driver.service != "winusb" || driver.section != "WINUSB" {
            return Ok(false);
        }
        let mut class = GUID::default();
        let mut label = [0u16; 64];
        ok(
            unsafe {
                SetupDiGetINFClassW(
                    from.as_ptr(),
                    &mut class,
                    label.as_mut_ptr(),
                    label.len() as u32,
                    null_mut(),
                )
            },
            "WinUSB class",
        )?;
        if guid(class) != USB_DEVICE {
            return Err("wrong WinUSB setup class");
        }
        let raw = unsafe { SetupOpenInfFileW(from.as_ptr(), null(), INF_STYLE_WIN4, null_mut()) };
        if raw == INVALID_HANDLE_VALUE || raw.is_null() {
            return Err("read inbox INF");
        }
        let inf = Inf(raw);
        if !inf.has("WINUSB.NT.Services", "AddService", "WINUSB")
            || !inf.has("WINUSB.NT.Services", "AddService", "WINUSB.AddService")
            || inf.first("WINUSB.AddService", "ServiceBinary").is_none()
        {
            return Err("unexpected WinUSB service");
        }
    } else if driver.service == "winusb" {
        let raw = unsafe { SetupOpenInfFileW(from.as_ptr(), null(), INF_STYLE_WIN4, null_mut()) };
        if raw == INVALID_HANDLE_VALUE || raw.is_null() {
            return Err("open staged bridge metadata");
        }
        Inf(raw).bridge(&driver.section)?;
    } else {
        let mut guid_value = GUID::default();
        let mut class = [0u16; 64];
        ok(
            unsafe {
                SetupDiGetINFClassW(
                    from.as_ptr(),
                    &mut guid_value,
                    class.as_mut_ptr(),
                    class.len() as u32,
                    null_mut(),
                )
            },
            "original class",
        )?;
        if guid(guid_value) != BLUETOOTH {
            return Err("original class mismatch");
        }
    }
    Ok(true)
}
