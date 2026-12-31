//! The pre-provisioned machine key is the sole durable authority. Never
//! create it, look for a plan near the EXE or fall back to per-user state.
use crate::{
    contract::{Profile, Record, LIMIT},
    os::{self, ok},
    Result,
};
use alloc::vec::Vec;
use core::ptr::{addr_of, null, null_mut};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{Foundation::*, Security::*, System::Registry::*},
};

const PATH: PCWSTR = w!(r"SYSTEM\CurrentControlSet\Services\TrayPodsAap\Parameters");
const PLAN: PCWSTR = w!("Plan");
const RECOVERY: PCWSTR = w!("Recovery");
const HOLD: PCWSTR = w!("PendingReboot");
pub(super) const WAIT: &str = "deferred until system restart";
static WAIT_LOCAL: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

pub(super) struct Store(HKEY);
impl Drop for Store {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
fn trusted(sid: PSID) -> bool {
    if sid.is_null() {
        return false;
    }
    os::sid_string(sid).is_ok_and(|s| matches!(s.as_str(), "S-1-5-18" | "S-1-5-32-544"))
}
impl Store {
    pub fn open() -> Result<Self> {
        let mut key = null_mut();
        if unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PATH,
                0,
                KEY_READ | KEY_SET_VALUE | KEY_CREATE_SUB_KEY | KEY_WOW64_64KEY,
                &mut key,
            )
        } != ERROR_SUCCESS
        {
            return Err("no machine plan store");
        }
        let store = Self(key);
        store.protected()?;
        Ok(store)
    }
    fn protected(&self) -> Result<()> {
        // The plan includes device identities. Reject even read grants to
        // non-administrators. Only plain SYSTEM/Administrators allow ACEs.
        let mut buf = vec![0u64; 2048];
        let mut size = (buf.len() * 8) as u32;
        let sd = buf.as_mut_ptr().cast();
        let mut owner = null_mut();
        let mut acl = null_mut();
        let (mut present, mut def) = (0, 0);
        if unsafe {
            RegGetKeySecurity(
                self.0,
                DACL_SECURITY_INFORMATION | OWNER_SECURITY_INFORMATION,
                sd,
                &mut size,
            )
        } != ERROR_SUCCESS
            || unsafe { IsValidSecurityDescriptor(sd) } == 0
        {
            return Err("store security");
        }
        ok(
            unsafe { GetSecurityDescriptorOwner(sd, &mut owner, &mut def) },
            "store owner",
        )?;
        ok(
            unsafe { GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut def) },
            "store ACL",
        )?;
        if !trusted(owner) || present == 0 || acl.is_null() || unsafe { IsValidAcl(acl) } == 0 {
            return Err("untrusted plan key");
        }
        let count = unsafe { (*acl).AceCount } as u32;
        if count == 0 {
            return Err("no grants");
        }
        for i in 0..count {
            let mut ptr = null_mut();
            ok(unsafe { GetAce(acl, i, &mut ptr) }, "inspect plan ACL")?;
            if ptr.is_null() {
                return Err("empty ACE");
            }
            let hdr = unsafe { ptr.cast::<ACE_HEADER>().read() };
            if hdr.AceType != 0 || (hdr.AceSize as usize) < size_of::<ACCESS_ALLOWED_ACE>() + 4 {
                return Err("unexpected plan ACL");
            }
            let sid = unsafe {
                addr_of!((*ptr.cast::<ACCESS_ALLOWED_ACE>()).SidStart)
                    .cast_mut()
                    .cast()
            };
            // IsValidAcl validated the SID layout of this conventional ACE.
            if !trusted(sid) {
                return Err("untrusted plan reader");
            }
        }
        Ok(())
    }
    fn read(&self, name: PCWSTR) -> Result<Option<Vec<u8>>> {
        let mut bytes = vec![0; LIMIT];
        let mut size = LIMIT as u32;
        let mut ty = 0;
        match unsafe {
            RegQueryValueExW(self.0, name, null(), &mut ty, bytes.as_mut_ptr(), &mut size)
        } {
            ERROR_FILE_NOT_FOUND => Ok(None),
            ERROR_SUCCESS if ty == REG_BINARY && size > 0 && size <= LIMIT as u32 => {
                bytes.truncate(size as usize);
                Ok(Some(bytes))
            }
            _ => Err("plan or recovery record unreadable"),
        }
    }
    pub fn profile(&self) -> Result<Profile> {
        self.protected()?;
        let data = self.read(PLAN)?.ok_or("missing plan")?;
        Profile::parse(core::str::from_utf8(&data).map_err(|_| "plan encoding")?)
    }
    // DiInstallDevice can defer the binding until a full OS restart.
    // A volatile marker survives an SCM process restart but not unloading
    // the machine hive. A stale apparent "original" is not proof of rollback.
    pub fn defer_until_restart(&self) -> Result<()> {
        WAIT_LOCAL.store(true, core::sync::atomic::Ordering::Release);
        let mut key = null_mut();
        if unsafe {
            RegCreateKeyExW(
                self.0,
                HOLD,
                0,
                null(),
                REG_OPTION_VOLATILE,
                KEY_READ,
                null(),
                &mut key,
                null_mut(),
            )
        } != ERROR_SUCCESS
        {
            return Err("could not persist reboot barrier");
        }
        drop(Store(key));
        Ok(())
    }
    pub fn stored(&self) -> Result<Option<Vec<u8>>> {
        self.protected()?;
        if WAIT_LOCAL.load(core::sync::atomic::Ordering::Acquire) {
            return Err(WAIT);
        }
        let mut marker = null_mut();
        match unsafe { RegOpenKeyExW(self.0, HOLD, 0, KEY_READ, &mut marker) } {
            ERROR_FILE_NOT_FOUND => {}
            ERROR_SUCCESS => {
                drop(Store(marker));
                return Err(WAIT);
            }
            _ => return Err("cannot verify reboot state"),
        }
        self.read(RECOVERY)
    }
    pub fn replace(&mut self, was: Option<&[u8]>, next: Option<&[u8]>) -> Result<()> {
        // A single SCM owner serialises changes. A foreign/corrupt record
        // blocks the operation. Both transitions are read back and flushed.
        if self.stored()?.as_deref() != was {
            return Err("different recovery owner");
        }
        let result = match (was, next) {
            (None, Some(b)) => {
                let r = Record::parse(b)?;
                if r.target != self.profile()?.target {
                    return Err("provision changed");
                }
                unsafe {
                    RegSetValueExW(self.0, RECOVERY, 0, REG_BINARY, b.as_ptr(), b.len() as u32)
                }
            }
            (Some(old), Some(b)) => {
                let next = Record::parse(b)?;
                if Record::parse(old)?.successor(next.phase.clone())? != next {
                    return Err("changed owner during class switch");
                }
                unsafe {
                    RegSetValueExW(self.0, RECOVERY, 0, REG_BINARY, b.as_ptr(), b.len() as u32)
                }
            }
            (Some(_), None) => unsafe { RegDeleteValueW(self.0, RECOVERY) },
            _ => return Err("invalid journal transition"),
        };
        if result != ERROR_SUCCESS
            || unsafe { RegFlushKey(self.0) } != ERROR_SUCCESS
            || self.stored()?.as_deref() != next
        {
            return Err("recovery flush or readback");
        }
        Ok(())
    }
}
