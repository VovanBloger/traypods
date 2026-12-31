//! An explicit private plan only. Never delete or rewrite Recovery,
//! PendingReboot, another value or another application's configuration.
use super::security::{self, Security};
use crate::{
    digest::sha,
    engine::{self, Fault, Res},
    receipt::Receipt,
};
use alloc::vec::Vec;
use core::ptr::{null, null_mut};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{Foundation::*, Security::Authorization::SE_REGISTRY_KEY, System::Registry::*},
};

const PATH: PCWSTR = w!(r"SYSTEM\CurrentControlSet\Services\TrayPodsAap\Parameters");
const PLAN: PCWSTR = w!("Plan");
const OWNER: PCWSTR = w!("SetupOwner");
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
impl Key {
    fn open() -> Res<Option<Key>> {
        let mut h = null_mut();
        let rc = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PATH,
                0,
                KEY_READ | KEY_WOW64_64KEY,
                &mut h,
            )
        };
        if rc == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if rc != ERROR_SUCCESS {
            return Err(Fault::Permission);
        }
        let key = Key(h);
        security::private(key.0, SE_REGISTRY_KEY)?;
        Ok(Some(key))
    }
    fn get(&self, name: PCWSTR) -> Res<Option<Vec<u8>>> {
        let mut data = vec![0; 4096];
        let mut len = data.len() as u32;
        let mut ty = 0;
        let rc =
            unsafe { RegQueryValueExW(self.0, name, null(), &mut ty, data.as_mut_ptr(), &mut len) };
        if rc == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if rc != ERROR_SUCCESS || ty != REG_BINARY || len == 0 || len > 4096 {
            return Err(Fault::Conflict);
        }
        data.truncate(len as usize);
        Ok(Some(data))
    }
    fn set(&self, key: PCWSTR, value: &[u8]) -> Res<()> {
        if unsafe {
            RegSetValueExW(
                self.0,
                key,
                0,
                REG_BINARY,
                value.as_ptr(),
                value.len() as u32,
            )
        } != ERROR_SUCCESS
            || self.get(key)?.as_deref() != Some(value)
        {
            return Err(Fault::Service);
        }
        Ok(())
    }
    fn counts(&self) -> Res<(u32, u32)> {
        let (mut keys, mut values) = (0, 0);
        if unsafe {
            RegQueryInfoKeyW(
                self.0,
                null_mut(),
                null_mut(),
                null(),
                &mut keys,
                null_mut(),
                null_mut(),
                &mut values,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        } != ERROR_SUCCESS
        {
            return Err(Fault::Service);
        }
        Ok((keys, values))
    }
}
// Reject even an orphan service registry key. The service manager may
// report absence while a previous product still owns its parameters.
pub fn vacant() -> Res<()> {
    let mut key = null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            w!(r"SYSTEM\CurrentControlSet\Services\TrayPodsAap"),
            0,
            KEY_READ | KEY_WOW64_64KEY,
            &mut key,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(()),
        ERROR_SUCCESS => {
            drop(Key(key));
            Err(Fault::Conflict)
        }
        _ => Err(Fault::Permission),
    }
}
pub fn absent() -> Res<()> {
    if Key::open()?.is_some() {
        return Err(Fault::Conflict);
    }
    Ok(())
}
pub fn create(r: &Receipt, plan: &[u8]) -> Res<()> {
    absent()?;
    if sha(plan) != Some(r.plan) {
        return Err(Fault::Plan);
    }
    let sd = Security::new()?;
    let mut h = null_mut();
    let mut mode = 0;
    if unsafe {
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            PATH,
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_READ | KEY_SET_VALUE | KEY_WOW64_64KEY,
            sd.attrs(),
            &mut h,
            &mut mode,
        )
    } != ERROR_SUCCESS
    {
        return Err(Fault::Permission);
    }
    let key = Key(h);
    if mode != REG_CREATED_NEW_KEY {
        return Err(Fault::Conflict);
    }
    security::private(key.0, SE_REGISTRY_KEY)?;
    key.set(OWNER, &r.id.get().to_le_bytes())?;
    key.set(PLAN, plan)?;
    if unsafe { RegFlushKey(key.0) } != ERROR_SUCCESS {
        return Err(Fault::Service);
    }
    clear_of_recovery(r)
}
pub fn profile(r: &Receipt) -> Res<Vec<u8>> {
    let key = Key::open()?.ok_or(Fault::Conflict)?;
    if key.get(OWNER)?.as_deref() != Some(&r.id.get().to_le_bytes()) {
        return Err(Fault::Conflict);
    }
    let plan = key.get(PLAN)?.ok_or(Fault::Conflict)?;
    if sha(&plan) != Some(r.plan) {
        return Err(Fault::Conflict);
    }
    engine::enroll(&plan)?;
    Ok(plan)
}
pub fn clear_of_recovery(r: &Receipt) -> Res<()> {
    if traypods_aap_service::pending_return(&profile(r)?) != Ok(false) {
        return Err(Fault::ReturnPending);
    }
    Ok(())
}
pub fn remove(r: &Receipt) -> Res<()> {
    let Some(key) = Key::open()? else {
        return Ok(());
    };
    let counts = key.counts()?;
    if counts.0 != 0 {
        return Err(Fault::ReturnPending);
    }
    match (key.get(OWNER)?, key.get(PLAN)?, counts.1) {
        (Some(_), Some(_), 2) => clear_of_recovery(r)?,
        (Some(owner), None, 1) if r.incomplete && owner == r.id.get().to_le_bytes() => (),
        (None, None, 0) => return Err(Fault::UnknownOwner),
        _ => return Err(Fault::ReturnPending),
    }
    if key.counts()? != counts {
        return Err(Fault::ReturnPending);
    }
    drop(key);
    // The exact service is disabled and stopped before this non-recursive delete.
    if unsafe { RegDeleteKeyExW(HKEY_LOCAL_MACHINE, PATH, KEY_WOW64_64KEY, 0) } != ERROR_SUCCESS {
        return Err(Fault::Service);
    }
    absent()
}
