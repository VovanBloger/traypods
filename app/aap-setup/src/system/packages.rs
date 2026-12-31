//! Publish without replacing any existing OEM INF. The extension is staged
//! for PnP to discover when our new virtual root is created. There is no
//! machine-wide update of matching USB hubs and no forced package removal.
use super::{
    files::{self, Home},
    local, text, wide,
};
use crate::{
    digest::sha,
    engine::{Fault, Res},
    pack::PARTS,
    receipt::{Receipt, OEM_LIMIT},
};
use alloc::string::String;
use core::ptr::{null, null_mut};
use windows_sys::Win32::{
    Devices::DeviceAndDriverInstallation::*, Foundation::*, Storage::FileSystem::*,
    System::SystemInformation::GetSystemWindowsDirectoryW,
};

pub fn oem(number: u32) -> String {
    format!("oem{number}.inf")
}
fn number(file: &str) -> Res<u32> {
    let file = file.to_ascii_lowercase();
    let n = file
        .strip_prefix("oem")
        .and_then(|s| s.strip_suffix(".inf"))
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|v| *v <= OEM_LIMIT)
        .ok_or(Fault::UnknownOwner)?;
    if oem(n) != file {
        return Err(Fault::UnknownOwner);
    }
    Ok(n)
}
pub(super) fn windows_dir() -> Res<String> {
    let mut v = [0u16; 260];
    let n = unsafe { GetSystemWindowsDirectoryW(v.as_mut_ptr(), 260) };
    if n == 0 || n >= 260 {
        return Err(Fault::Driver);
    }
    let windows = text(&v)?;
    if !local(&windows) {
        return Err(Fault::Driver);
    }
    Ok(windows)
}
fn system_inf() -> Res<String> {
    Ok(format!(r"{}\INF", windows_dir()?))
}

struct Find(HANDLE);
impl Drop for Find {
    fn drop(&mut self) {
        unsafe {
            FindClose(self.0);
        }
    }
}
/// Only detect pre-existing packages or an uncertain result. Never select
/// a package to remove by searching. A saved publication number is required.
const OLD: [(usize, [u8; 32]); 6] = [
    (
        11804,
        [
            175, 66, 5, 109, 95, 66, 32, 32, 239, 227, 112, 55, 139, 79, 162, 113, 105, 69, 119,
            94, 134, 142, 141, 105, 138, 96, 9, 236, 247, 27, 237, 179,
        ],
    ),
    (
        2052,
        [
            4, 53, 188, 107, 2, 38, 87, 81, 66, 161, 151, 80, 232, 74, 200, 202, 158, 101, 20, 40,
            177, 22, 5, 119, 140, 60, 142, 97, 186, 195, 160, 87,
        ],
    ),
    (
        68120,
        [
            140, 170, 27, 139, 90, 3, 156, 116, 32, 194, 23, 117, 28, 21, 61, 112, 176, 100, 21,
            75, 103, 239, 135, 9, 191, 195, 44, 186, 29, 119, 169, 121,
        ],
    ),
    (
        11759,
        [
            126, 226, 235, 111, 138, 34, 198, 240, 139, 136, 18, 20, 51, 94, 126, 60, 211, 57, 200,
            175, 171, 71, 34, 50, 147, 192, 166, 82, 255, 171, 109, 132,
        ],
    ),
    (
        2791,
        [
            53, 74, 108, 38, 128, 39, 30, 243, 216, 124, 138, 74, 211, 7, 103, 106, 235, 76, 211,
            25, 160, 188, 250, 193, 239, 49, 142, 169, 211, 29, 71, 5,
        ],
    ),
    (
        141944,
        [
            248, 97, 72, 104, 141, 179, 32, 204, 55, 140, 13, 129, 100, 103, 112, 119, 148, 182,
            176, 118, 205, 159, 31, 89, 77, 240, 33, 159, 51, 21, 10, 63,
        ],
    ),
];

fn spec(id: usize, old: bool) -> (usize, [u8; 32]) {
    if old {
        OLD[id]
    } else {
        let p = &PARTS[id];
        (p.end - p.start, p.hash)
    }
}
fn matches(path: &str, id: usize, old: bool) -> Res<bool> {
    let (size, hash) = spec(id, old);
    let Some(data) = files::read(path, size, false)? else {
        return Ok(false);
    };
    if sha(&data) != Some(hash) {
        return Err(Fault::Conflict);
    }
    Ok(true)
}
fn present(index: usize) -> Res<bool> {
    Ok(find(index, false)?.is_some())
}
pub(super) fn find(index: usize, old: bool) -> Res<Option<u32>> {
    let mut found = None;
    let root = system_inf()?;
    let id = 3 * index + 1;
    let (size, hash) = spec(id, old);
    let mut item = WIN32_FIND_DATAW::default();
    let raw = unsafe { FindFirstFileW(wide(&format!(r"{root}\oem*.inf")).as_ptr(), &mut item) };
    if raw == INVALID_HANDLE_VALUE {
        return if unsafe { GetLastError() } == ERROR_FILE_NOT_FOUND {
            Ok(None)
        } else {
            Err(Fault::Driver)
        };
    }
    let it = Find(raw);
    loop {
        if item.nFileSizeHigh == 0 && item.nFileSizeLow as usize == size {
            let file = text(&item.cFileName)?;
            if number(&file).is_ok() {
                let bytes =
                    files::read(&format!(r"{root}\{file}"), size, false)?.ok_or(Fault::Driver)?;
                if sha(&bytes) == Some(hash) && found.replace(number(&file)?).is_some() {
                    return Err(Fault::Conflict);
                }
            }
        }
        if unsafe { FindNextFileW(it.0, &mut item) } == 0 {
            return if unsafe { GetLastError() } == ERROR_NO_MORE_FILES {
                Ok(found)
            } else {
                Err(Fault::Driver)
            };
        }
    }
}
pub fn vacant() -> Res<()> {
    if present(0)? || present(1)? {
        return Err(Fault::Conflict);
    }
    Ok(())
}
pub fn publish(home: &Home, index: usize) -> Res<Option<u32>> {
    let inf = home.file(3 * index + 1);
    let mut path = [0u16; 520];
    if unsafe {
        SetupCopyOEMInfW(
            wide(&inf).as_ptr(),
            wide(&home.path).as_ptr(),
            SPOST_PATH,
            SP_COPY_NOOVERWRITE,
            path.as_mut_ptr(),
            path.len() as u32,
            null_mut(),
            null_mut(),
        )
    } == 0
    {
        return if unsafe { GetLastError() } == ERROR_FILE_EXISTS {
            Err(Fault::Conflict)
        } else {
            Err(Fault::Driver)
        };
    }
    let published = text(&path)?;
    let (parent, name) = published.rsplit_once('\\').ok_or(Fault::UnknownOwner)?;
    if !parent.eq_ignore_ascii_case(&system_inf()?) {
        return Err(Fault::UnknownOwner);
    }
    Ok(Some(number(name)?))
}
/// Check all three original hashes in DriverStore, not just a reusable oemN.
fn installed(index: usize, n: u32) -> Res<Option<(String, String)>> {
    verified(index, n, false)
}
pub(super) fn verified(index: usize, n: u32, old: bool) -> Res<Option<(String, String)>> {
    let path = format!("{}\\{}", system_inf()?, oem(n));
    let inf = 3 * index + 1;
    if !matches(&path, inf, old)? {
        return Ok(None);
    }
    let mut loc = [0u16; 520];
    if unsafe {
        SetupGetInfDriverStoreLocationW(
            wide(&path).as_ptr(),
            null(),
            null(),
            loc.as_mut_ptr(),
            520,
            null_mut(),
        )
    } == 0
    {
        return Err(Fault::Driver);
    }
    let mut check = [0u16; 520];
    if unsafe { SetupGetInfPublishedNameW(loc.as_ptr(), check.as_mut_ptr(), 520, null_mut()) } == 0
        || !super::common::published_matches(&text(&check)?, &path, &oem(n))
    {
        return Err(Fault::Conflict);
    }
    let location = text(&loc)?;
    let (base, name) = location.rsplit_once('\\').ok_or(Fault::Driver)?;
    if !local(base) || !name.eq_ignore_ascii_case(PARTS[inf].name) {
        return Err(Fault::Conflict);
    }
    for (i, part) in PARTS.iter().enumerate().skip(3 * index).take(3) {
        let f = format!("{}\\{}", base, part.name);
        if !matches(&f, i, old)? {
            return Err(Fault::Conflict);
        }
    }
    crate::trust::set(base, 3 * index).map_err(|_| Fault::Trust)?;
    Ok(Some((
        path,
        format!(r"{}\{}", base, PARTS[3 * index + 2].name),
    )))
}
pub(super) fn image(r: &Receipt, i: usize) -> Res<String> {
    let n = r.published[i].ok_or(Fault::UnknownOwner)?;
    Ok(installed(i, n)?.ok_or(Fault::Driver)?.1)
}
pub fn check(r: &Receipt) -> Res<String> {
    let [Some(filter), Some(ude)] = r.published else {
        return Err(Fault::UnknownOwner);
    };
    installed(0, filter)?.ok_or(Fault::Driver)?;
    Ok(installed(1, ude)?.ok_or(Fault::Driver)?.0)
}
pub fn unpublish(r: &Receipt, index: usize) -> Res<()> {
    let Some(n) = r.published[index] else {
        return if present(index)? {
            Err(Fault::UnknownOwner)
        } else {
            Ok(())
        };
    };
    if installed(index, n)?.is_none() {
        return Ok(());
    }
    // SetupAPI will also protect packages in use on non-present devices.
    if unsafe { SetupUninstallOEMInfW(wide(&oem(n)).as_ptr(), 0, null()) } == 0 {
        return Err(Fault::Busy);
    }
    if installed(index, n)?.is_some() {
        return Err(Fault::Busy);
    }
    Ok(())
}

// Only the extension we just published, never a device class or an OEM name discovered by search.
pub(super) fn restore_filter(r: &Receipt) -> Res<()> {
    let x = r.shared.filter(|x| x.upgrade).ok_or(Fault::UnknownOwner)?;
    verified(0, x.original[0], true)?.ok_or(Fault::UnknownOwner)?;
    let n = r.published[0].ok_or(Fault::UnknownOwner)?;
    let Some((path, _)) = verified(0, n, false)? else {
        return Ok(());
    };
    let mut reboot = 0;
    let ok = unsafe { DiUninstallDriverW(null_mut(), wide(&path).as_ptr(), 0, &mut reboot) };
    if reboot != 0 {
        return Err(Fault::Reboot);
    }
    if ok == 0 || verified(0, n, false)?.is_some() {
        return Err(Fault::ReturnPending);
    }
    Ok(())
}
