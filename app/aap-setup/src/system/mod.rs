//! The only setup backend allowed to change system state. Neither the
//! default build nor a cargo test binary can contain this module.
mod controller;
#[path = "../storage.rs"]
mod files;
mod packages;
mod scm;
mod security;
mod settings;
mod ui;
use crate::{
    engine::{Fault, Machine, Res},
    pack::Package,
    receipt::{Receipt, Step},
};
use alloc::string::String;
use traypods_aap_service::Enrollment;
use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;

#[path = "../common.rs"]
mod common;
use common::{text, wide, Handle};
// SAFETY: ptr is a Windows-allocated, NUL-terminated PWSTR or is readable
// up to len. Never form a slice larger than the returned string.
unsafe fn bounded(ptr: *const u16, len: usize) -> Res<String> {
    if ptr.is_null() || !ptr.is_aligned() {
        return Err(Fault::Files);
    }
    for i in 0..len {
        if unsafe { ptr.add(i).read() } == 0 {
            return text(unsafe { core::slice::from_raw_parts(ptr, i + 1) });
        }
    }
    Err(Fault::Files)
}
fn local(s: &str) -> bool {
    let v = s.as_bytes();
    v.len() > 3
        && v[0].is_ascii_alphabetic()
        && v[1..3] == *b":\\"
        && !s[3..].contains(['/', ':', '"', '\0'])
        && s[3..]
            .split('\\')
            .all(|p| !p.is_empty() && !p.ends_with(['.', ' ']))
        && unsafe { GetDriveTypeW(wide(&s[..3]).as_ptr()) == 3 }
}
fn root() -> Res<String> {
    use core::ptr::null_mut;
    use windows_sys::Win32::{
        Storage::FileSystem::*,
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_ProgramFilesX64, SHGetKnownFolderPath},
    };
    let mut ptr = null_mut();
    let h = unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramFilesX64, 0, null_mut(), &mut ptr) };
    if h < 0 || ptr.is_null() {
        return Err(Fault::Files);
    }
    let root = unsafe { bounded(ptr, 260) };
    unsafe {
        CoTaskMemFree(ptr.cast());
    }
    let root = root?;
    if !local(&root) || root.encode_utf16().count() > 175 {
        return Err(Fault::Files);
    }
    let attr = unsafe { GetFileAttributesW(wide(&root).as_ptr()) };
    if attr == INVALID_FILE_ATTRIBUTES
        || attr & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)
            != FILE_ATTRIBUTE_DIRECTORY
    {
        return Err(Fault::Files);
    }
    Ok(format!(r"{root}\TrayPods AirPods"))
}
// Both vendor packages are for native Windows x64. The USB extension
// requires build 18362. The manifest declares Windows 10 compatibility.
fn supported() -> bool {
    use windows_sys::Win32::System::{
        SystemInformation::*,
        Threading::{GetCurrentProcess, IsWow64Process2},
    };
    let (mut process, mut native) = (0, 0);
    let mut v = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    unsafe {
        IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) != 0
            && process == IMAGE_FILE_MACHINE_UNKNOWN
            && native == IMAGE_FILE_MACHINE_AMD64
            && GetVersionExW(&mut v) != 0
            && v.dwMajorVersion >= 10
            && v.dwBuildNumber >= 18362
    }
}
struct System(files::Home, Option<crate::receipt::Shared>);
impl Machine for System {
    fn read(&self) -> Res<Option<Receipt>> {
        self.0.receipt()
    }
    fn write(&mut self, old: Option<Receipt>, new: Option<Receipt>) -> Res<()> {
        self.0.write(old, new)
    }
    fn bindings(&self, r: &Receipt) -> Res<[[u8; 32]; 2]> {
        Ok([scm::capture(r, 0)?, scm::capture(r, 1)?])
    }
    fn shared(&self) -> Option<crate::receipt::Shared> {
        self.1
    }
    fn preflight(&self, e: &Enrollment) -> Res<()> {
        if e.sid() != security::operator()? {
            return Err(Fault::Permission);
        }
        if controller::detect()? != self.1 {
            return Err(Fault::Conflict);
        }
        settings::vacant()?;
        e.check_staged_pair().map_err(|_| Fault::Unsupported)
    }
    fn accept_root(&self, r: &Receipt, e: &Enrollment) -> Res<()> {
        if !supported() || e.sid() != security::operator()? || scm::tray_present()? {
            return Err(Fault::Conflict);
        }
        settings::vacant()?;
        e.check_staged_pair().map_err(|_| Fault::Unsupported)?;
        self.0.host()?;
        controller::accept_root(r)?;
        self.0.clean(false)
    }
    fn apply(
        &mut self,
        r: &Receipt,
        step: Step,
        p: Option<&Package>,
        plan: &[u8],
    ) -> Res<Option<u32>> {
        ui::stage(step, false, r.shared);
        if let Some(x) = r.shared {
            if !x.upgrade {
                if let Some(i) = step.driver() {
                    controller::original_check(x)?;
                    return Ok(Some(x.original[i]));
                }
            } else if step.driver().is_some() {
                controller::original_check(x)?;
            }
        }
        match step {
            Step::Files => self.0.extract(p.ok_or(Fault::Trust)?)?,
            Step::Filter => return packages::publish(&self.0, 0),
            Step::Controller => return packages::publish(&self.0, 1),
            Step::Root => {
                if let Some(x) = r.shared {
                    controller::attach(r, x)?;
                } else {
                    scm::vacant()?;
                    controller::create(r)?;
                }
                self.0.clean(false)?;
            }
            Step::Service => scm::create(&self.0, r)?,
            Step::Settings => {
                scm::verify_stopped(&self.0, r)?;
                settings::create(r, plan)?;
            }
            Step::Start => {
                controller::ready(r)?;
                scm::start(&self.0, r)?;
            }
        }
        Ok(None)
    }
    fn undo(&mut self, r: &Receipt, step: Step) -> Res<()> {
        ui::stage(step, true, r.shared);
        if let Some(x) = r.shared {
            match step {
                Step::Root => return controller::restore(r, x),
                Step::Files => return self.0.clean(true),
                Step::Controller | Step::Filter if !x.upgrade => return Ok(()),
                Step::Controller | Step::Filter => controller::original_check(x)?,
                _ => {}
            }
        }
        match step {
            Step::Start => scm::stop(&self.0, r),
            Step::Settings => {
                scm::disable(&self.0, r)?;
                settings::remove(r)
            }
            Step::Service => scm::remove(&self.0, r),
            Step::Root => controller::remove(r),
            Step::Controller => packages::unpublish(r, 1),
            Step::Filter => packages::unpublish(r, 0),
            Step::Files => {
                packages::vacant()?;
                scm::retire(r, 1)?;
                scm::retire(r, 0)?;
                scm::vacant().map_err(|_| Fault::ReturnPending)?;
                self.0.clean(true)
            }
        }
    }
    fn healthy(&self, r: &Receipt) -> Res<()> {
        packages::check(r)?;
        controller::ready(r)?;
        scm::healthy(&self.0, r)
    }
}
pub fn entry(arg: Option<&[u8]>) -> i32 {
    ui::run(arg)
}
