//! The service executable and its receipts must never be writable by an
//! ordinary user. All regular files get explicit protection, even temp files.
use super::{wide, Handle};
use crate::engine::{Fault, Res};
use alloc::string::String;
use core::ptr::null_mut;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

pub use crate::policy::Security;
struct Descriptor(PSECURITY_DESCRIPTOR);
impl Drop for Descriptor {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0);
        }
    }
}

pub fn private(handle: HANDLE, kind: SE_OBJECT_TYPE) -> Res<()> {
    let (mut owner, mut acl, mut sd) = (null_mut(), null_mut(), null_mut());
    let code = unsafe {
        GetSecurityInfo(
            handle,
            kind,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut acl,
            null_mut(),
            &mut sd,
        )
    };
    if code != ERROR_SUCCESS || sd.is_null() {
        return Err(Fault::Permission);
    }
    let _guard = Descriptor(sd);
    let mask = match kind {
        SE_REGISTRY_KEY => windows_sys::Win32::System::Registry::KEY_ALL_ACCESS,
        SE_FILE_OBJECT => windows_sys::Win32::Storage::FileSystem::FILE_ALL_ACCESS,
        _ => return Err(Fault::Permission),
    };
    unsafe { crate::policy::verify(sd, mask) }
}
pub fn admin() -> bool {
    let mut value = 0;
    let mut sid = null_mut();
    if unsafe { ConvertStringSidToSidW(w!("S-1-5-32-544"), &mut sid) } == 0 {
        return false;
    }
    let _guard = Descriptor(sid);
    unsafe { CheckTokenMembership(null_mut(), sid, &mut value) != 0 && value != 0 }
}
pub fn operator() -> Res<String> {
    let mut handle = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) } == 0 {
        return Err(Fault::Permission);
    }
    let token = Handle::new(handle)?;
    let mut info = [0usize; 128];
    if unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            info.as_mut_ptr().cast(),
            size_of_val(&info) as u32,
            &mut 0,
        )
    } == 0
    {
        return Err(Fault::Permission);
    }
    let sid = unsafe { (*info.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let mut text = null_mut();
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return Err(Fault::Permission);
    }
    let _guard = Descriptor(text.cast());
    unsafe { super::bounded(text, 184) }
}
pub fn lock() -> Res<Handle> {
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let acl = Security::new()?;
    let name = wide(r"Global\TrayPods.Aap.Setup.1");
    unsafe {
        SetLastError(0);
    }
    let raw = unsafe { CreateMutexW(acl.attrs(), 0, name.as_ptr()) };
    let e = unsafe { GetLastError() };
    let keep = Handle::new(raw)?;
    if e == ERROR_ALREADY_EXISTS {
        return Err(Fault::Busy);
    }
    Ok(keep)
}

pub fn private_file(h: HANDLE) -> Res<()> {
    private(h, SE_FILE_OBJECT)
}
