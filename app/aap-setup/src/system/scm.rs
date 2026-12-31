//! Only the exact service this receipt created. Start after the private
//! parameters exist. Never kill a process or guess that a return finished.
use super::{bounded, files::Home, settings, wide};
use crate::{
    engine::{Fault, Res},
    receipt::Receipt,
};
use alloc::string::String;
use core::ptr::{addr_of, null, null_mut};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        System::{Services::*, SystemInformation::GetTickCount64, Threading::Sleep},
    },
};

const NAME: PCWSTR = w!("TrayPodsAap");
const QUERY: u32 = SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS;
const CHANGE: u32 = SERVICE_CHANGE_CONFIG;
const DELETE_ACCESS: u32 = 0x10000;
struct Sc(SC_HANDLE);
impl Drop for Sc {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
fn manager(access: u32) -> Res<Sc> {
    let handle = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT | access) };
    if handle.is_null() {
        return Err(Fault::Service);
    }
    Ok(Sc(handle))
}
fn find(name: PCWSTR, access: u32) -> Res<Option<Sc>> {
    let m = manager(0)?;
    let h = unsafe { OpenServiceW(m.0, name, access) };
    if !h.is_null() {
        return Ok(Some(Sc(h)));
    }
    match unsafe { GetLastError() } {
        ERROR_SERVICE_DOES_NOT_EXIST => Ok(None),
        ERROR_SERVICE_MARKED_FOR_DELETE => Err(Fault::Busy),
        _ => Err(Fault::Service),
    }
}
pub(super) fn tray_present() -> Res<bool> {
    Ok(find(NAME, SERVICE_QUERY_STATUS)?.is_some())
}
pub fn vacant() -> Res<()> {
    if tray_present()? {
        return Err(Fault::Conflict);
    }
    if shared_pair()? {
        Err(Fault::ExternalUsbip)
    } else {
        Ok(())
    }
}
pub(super) fn shared_pair() -> Res<bool> {
    let mut present = [false; 2];
    for (i, n) in KERNEL_NAMES.iter().enumerate() {
        present[i] = find(wide(n).as_ptr(), SERVICE_QUERY_STATUS)?.is_some();
    }
    match present {
        [true, true] => Ok(true),
        [false, false] => Ok(false),
        _ => Err(Fault::ExternalUsbip),
    }
}
pub(super) fn validate_image(i: usize, path: &str) -> Res<()> {
    let r = Receipt::begin(core::num::NonZeroU128::MIN, [1; 32]);
    let k = find(wide(KERNEL_NAMES[i]).as_ptr(), QUERY)?
        .ok_or(Fault::ExternalUsbip)?
        .kernel(&r, i)?;
    if !k.image.eq_ignore_ascii_case(path)
        || k.start != SERVICE_DEMAND_START
        || k.state != SERVICE_RUNNING
    {
        return Err(Fault::ExternalUsbip);
    }
    Ok(())
}
fn display(r: &Receipt) -> String {
    format!("TrayPods AirPods · {:032X}", r.id.get())
}
fn image(h: &Home) -> Res<String> {
    Ok(format!("\"{}\"", h.host()?))
}
fn ours(home: &Home, r: &Receipt, access: u32) -> Res<Sc> {
    let sc = find(NAME, QUERY | access)?.ok_or(Fault::Conflict)?;
    sc.verify(home, r)?;
    Ok(sc)
}
impl Sc {
    fn verify(&self, h: &Home, r: &Receipt) -> Res<u32> {
        let mut buf = vec![0u64; 1024];
        let bytes = buf.len() * 8;
        let start = buf.as_mut_ptr();
        if unsafe { QueryServiceConfigW(self.0, start.cast(), bytes as u32, &mut 0) } == 0 {
            return Err(Fault::Service);
        }
        let c = unsafe { &*start.cast::<QUERY_SERVICE_CONFIGW>() };
        let check = |s: *const u16| -> Res<String> {
            let addr = s as usize;
            if !s.is_aligned()
                || addr < start as usize + size_of::<QUERY_SERVICE_CONFIGW>()
                || addr >= start as usize + bytes
            {
                return Err(Fault::Conflict);
            }
            unsafe { bounded(s, (start as usize + bytes - addr) / 2) }
        };
        if c.dwServiceType != SERVICE_WIN32_OWN_PROCESS
            || c.dwErrorControl != SERVICE_ERROR_NORMAL
            || !matches!(
                c.dwStartType,
                SERVICE_AUTO_START | SERVICE_DISABLED | SERVICE_DEMAND_START
            )
            || check(c.lpBinaryPathName)? != image(h)?
            || check(c.lpDisplayName)? != display(r)
            || !check(c.lpServiceStartName)?.eq_ignore_ascii_case("LocalSystem")
        {
            return Err(Fault::Conflict);
        }
        Ok(c.dwStartType)
    }
    fn state(&self) -> Res<u32> {
        let mut status = SERVICE_STATUS::default();
        if unsafe { QueryServiceStatus(self.0, &mut status) } == 0
            || status.dwServiceType != SERVICE_WIN32_OWN_PROCESS
        {
            return Err(Fault::Service);
        }
        Ok(status.dwCurrentState)
    }
    fn change(&self, mode: u32) -> Res<()> {
        if unsafe {
            ChangeServiceConfigW(
                self.0,
                SERVICE_NO_CHANGE,
                mode,
                SERVICE_NO_CHANGE,
                null(),
                null(),
                null_mut(),
                null(),
                null(),
                null(),
                null(),
            )
        } == 0
        {
            return Err(Fault::Service);
        }
        Ok(())
    }
    fn recovery(&self) -> Res<()> {
        let mut actions = [
            SC_ACTION {
                Type: SC_ACTION_RESTART,
                Delay: 3000,
            },
            SC_ACTION {
                Type: SC_ACTION_RESTART,
                Delay: 10000,
            },
            SC_ACTION {
                Type: SC_ACTION_NONE,
                Delay: 0,
            },
        ];
        let policy = SERVICE_FAILURE_ACTIONSW {
            dwResetPeriod: 86400,
            cActions: actions.len() as u32,
            lpsaActions: actions.as_mut_ptr(),
            ..Default::default()
        };
        let flag = SERVICE_FAILURE_ACTIONS_FLAG {
            fFailureActionsOnNonCrashFailures: 0,
        };
        if unsafe {
            ChangeServiceConfig2W(
                self.0,
                SERVICE_CONFIG_FAILURE_ACTIONS,
                addr_of!(policy).cast(),
            )
        } == 0
            || unsafe {
                ChangeServiceConfig2W(
                    self.0,
                    SERVICE_CONFIG_FAILURE_ACTIONS_FLAG,
                    addr_of!(flag).cast(),
                )
            } == 0
        {
            return Err(Fault::Service);
        }
        Ok(())
    }
}
pub fn create(home: &Home, r: &Receipt) -> Res<()> {
    let m = manager(SC_MANAGER_CREATE_SERVICE)?;
    let h = unsafe {
        CreateServiceW(
            m.0,
            NAME,
            wide(&display(r)).as_ptr(),
            QUERY | CHANGE | SERVICE_START,
            SERVICE_WIN32_OWN_PROCESS,
            SERVICE_DEMAND_START,
            SERVICE_ERROR_NORMAL,
            wide(&image(home)?).as_ptr(),
            null(),
            null_mut(),
            null(),
            null(),
            null(),
        )
    };
    if h.is_null() {
        return Err(Fault::Service);
    }
    let sc = Sc(h);
    if sc.verify(home, r)? != SERVICE_DEMAND_START || sc.state()? != SERVICE_STOPPED {
        return Err(Fault::Conflict);
    }
    sc.recovery()
}
pub fn verify_stopped(home: &Home, r: &Receipt) -> Res<()> {
    let s = ours(home, r, 0)?;
    if s.state()? != SERVICE_STOPPED || s.verify(home, r)? != SERVICE_DEMAND_START {
        return Err(Fault::Conflict);
    }
    Ok(())
}
pub fn start(home: &Home, r: &Receipt) -> Res<()> {
    let s = ours(home, r, SERVICE_START | CHANGE)?;
    verify_stopped(home, r)?;
    let plan = settings::profile(r)?;
    settings::clear_of_recovery(r)?;
    s.change(SERVICE_AUTO_START)?;
    if s.verify(home, r)? != SERVICE_AUTO_START || unsafe { StartServiceW(s.0, 0, null()) } == 0 {
        return Err(Fault::Start);
    }
    let start = unsafe { GetTickCount64() };
    loop {
        match s.state()? {
            SERVICE_START_PENDING => (),
            SERVICE_RUNNING => {
                if traypods_aap_service::online(&plan) == Ok(true) {
                    return Ok(());
                }
            }
            _ => return Err(Fault::Start),
        }
        if unsafe { GetTickCount64() }.saturating_sub(start) > 45000 {
            return Err(Fault::Start);
        }
        unsafe { Sleep(150) }
    }
}
pub fn healthy(home: &Home, r: &Receipt) -> Res<()> {
    let s = ours(home, r, 0)?;
    if s.verify(home, r)? != SERVICE_AUTO_START
        || s.state()? != SERVICE_RUNNING
        || traypods_aap_service::online(&settings::profile(r)?) != Ok(true)
        || s.state()? != SERVICE_RUNNING
    {
        return Err(Fault::Start);
    }
    Ok(())
}
pub fn stop(home: &Home, r: &Receipt) -> Res<()> {
    let s = ours(home, r, SERVICE_STOP | CHANGE)?;
    settings::profile(r)?;
    let start = unsafe { GetTickCount64() };
    let mut sent = false;
    loop {
        match s.state()? {
            SERVICE_STOPPED => break,
            SERVICE_RUNNING if !sent => {
                let ok = unsafe {
                    ControlService(s.0, SERVICE_CONTROL_STOP, &mut SERVICE_STATUS::default())
                };
                if ok != 0 {
                    sent = true;
                } else if !matches!(
                    unsafe { GetLastError() },
                    ERROR_SERVICE_NOT_ACTIVE | ERROR_SERVICE_CANNOT_ACCEPT_CTRL
                ) {
                    return Err(Fault::Busy);
                }
            }
            SERVICE_RUNNING | SERVICE_START_PENDING | SERVICE_STOP_PENDING => (),
            _ => return Err(Fault::Service),
        }
        if unsafe { GetTickCount64() }.saturating_sub(start) > 60000 {
            return Err(Fault::Busy);
        }
        unsafe { Sleep(150) }
    }
    // A stopped service alone does not prove restoration. Keep automatic
    // recovery available until the service itself has cleared its journal.
    settings::clear_of_recovery(r)?;
    disable(home, r)
}
pub fn disable(home: &Home, r: &Receipt) -> Res<()> {
    let s = ours(home, r, CHANGE)?;
    if s.state()? != SERVICE_STOPPED {
        return Err(Fault::Busy);
    }
    if s.verify(home, r)? != SERVICE_DISABLED {
        s.change(SERVICE_DISABLED)?;
    }
    if s.state()? != SERVICE_STOPPED || s.verify(home, r)? != SERVICE_DISABLED {
        return Err(Fault::Busy);
    }
    Ok(())
}
pub fn remove(home: &Home, r: &Receipt) -> Res<()> {
    settings::absent()?;
    let s = match find(NAME, QUERY | DELETE_ACCESS) {
        Ok(Some(s)) => s,
        Ok(None) => return Ok(()),
        Err(Fault::Busy) => return wait_removed(NAME),
        Err(e) => return Err(e),
    };
    let mode = s.verify(home, r)?;
    if s.state()? != SERVICE_STOPPED || !matches!(mode, SERVICE_DISABLED | SERVICE_DEMAND_START) {
        return Err(Fault::Busy);
    }
    if unsafe { DeleteService(s.0) } == 0 {
        return Err(Fault::Service);
    }
    drop(s);
    wait_removed(NAME)
}

use super::packages;
use crate::digest::Digest;
use crate::retire;

const KERNEL_NAMES: [&str; 2] = ["usbip2_filter", "usbip2_ude"];

struct Kernel {
    image: String,
    proof: Digest,
    start: u32,
    state: u32,
}

impl Sc {
    fn kernel(&self, r: &Receipt, i: usize) -> Res<Kernel> {
        let mut status = SERVICE_STATUS::default();
        if unsafe { QueryServiceStatus(self.0, &mut status) } == 0 {
            return Err(Fault::Service);
        }
        let mut buf = vec![0u64; 1024];
        let start = buf.as_mut_ptr();
        let bytes = buf.len() * 8;
        if unsafe { QueryServiceConfigW(self.0, start.cast(), bytes as u32, &mut 0) } == 0 {
            return Err(Fault::Service);
        }
        let c = unsafe { &*start.cast::<QUERY_SERVICE_CONFIGW>() };
        if c.dwServiceType != SERVICE_KERNEL_DRIVER
            || status.dwServiceType != SERVICE_KERNEL_DRIVER
            || c.dwErrorControl != [SERVICE_ERROR_SEVERE, SERVICE_ERROR_NORMAL][i]
        {
            return Err(Fault::UnknownOwner);
        }
        let string = |ptr: *const u16| -> Res<String> {
            let addr = ptr as usize;
            if !ptr.is_aligned()
                || addr < start as usize + size_of::<QUERY_SERVICE_CONFIGW>()
                || addr >= start as usize + bytes
            {
                return Err(Fault::Conflict);
            }
            unsafe { bounded(ptr, (start as usize + bytes - addr) / 2) }
        };
        let image = retire::path(&packages::windows_dir()?, &string(c.lpBinaryPathName)?)?;
        let proof = retire::proof(r.id, KERNEL_NAMES[i], &image, &string(c.lpDisplayName)?)?;
        Ok(Kernel {
            image,
            proof,
            start: c.dwStartType,
            state: status.dwCurrentState,
        })
    }
    fn independent(&self) -> bool {
        let (mut need, mut count) = (0, 0);
        let ok = unsafe {
            EnumDependentServicesW(
                self.0,
                SERVICE_STATE_ALL,
                null_mut(),
                0,
                &mut need,
                &mut count,
            )
        };
        ok != 0 && count == 0 && need == 0
    }
}

pub(super) fn capture(r: &Receipt, i: usize) -> Res<Digest> {
    let file = packages::image(r, i)?;
    let k = find(wide(KERNEL_NAMES[i]).as_ptr(), QUERY)?
        .ok_or(Fault::UnknownOwner)?
        .kernel(r, i)?;
    if !k.image.eq_ignore_ascii_case(&file)
        || k.start != SERVICE_DEMAND_START
        || k.state != SERVICE_RUNNING
    {
        return Err(Fault::UnknownOwner);
    }
    Ok(k.proof)
}

pub(super) fn retire(r: &Receipt, i: usize) -> Res<()> {
    use windows_sys::Win32::Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES};
    let name = wide(KERNEL_NAMES[i]);
    let sc = match find(
        name.as_ptr(),
        QUERY | SERVICE_ENUMERATE_DEPENDENTS | DELETE_ACCESS,
    ) {
        Ok(Some(sc)) => sc,
        Ok(None) => return Ok(()),
        Err(Fault::Busy) => return wait_removed(name.as_ptr()),
        Err(e) => return Err(e),
    };
    // One handle throughout: never reopen by name between validation and deletion.
    let verify = || -> Res<()> {
        let k = sc.kernel(r, i)?;
        if k.proof != r.bindings[i] {
            return Err(Fault::UnknownOwner);
        }
        let f = wide(&k.image);
        let absent = unsafe { GetFileAttributesW(f.as_ptr()) } == INVALID_FILE_ATTRIBUTES
            && matches!(
                unsafe { GetLastError() },
                ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND
            );
        retire::authorize(
            r.bindings[i],
            k.proof,
            k.start == SERVICE_DISABLED,
            k.state == SERVICE_STOPPED,
            absent,
            sc.independent(),
        )
    };
    verify()?;
    packages::vacant()?;
    verify()?;
    if unsafe { DeleteService(sc.0) } == 0 {
        return Err(Fault::ReturnPending);
    }
    drop(sc);
    wait_removed(name.as_ptr())
}

// A different process may still have the deleted service open. Never
// retry deletion by name. A replacement or a timeout keeps the journal.
fn wait_removed(name: *const u16) -> Res<()> {
    let started = unsafe { GetTickCount64() };
    loop {
        match find(name, SERVICE_QUERY_STATUS) {
            Ok(None) => return Ok(()),
            Ok(Some(_)) | Err(Fault::Busy)
                if unsafe { GetTickCount64() }.saturating_sub(started) < 2000 => {}
            _ => return Err(Fault::ReturnPending),
        }
        // Do not hold a probe handle during the delay.
        unsafe { Sleep(50) }
    }
}
