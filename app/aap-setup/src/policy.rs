//! The very same security descriptor and in-memory checks for setup and
//! tests. No application of ACLs or enumeration of machine objects here.
use crate::engine::{Fault, Res};
use core::ptr::{addr_of, null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
    },
};
pub struct Security(SECURITY_ATTRIBUTES);
impl Security {
    pub fn new() -> Res<Self> {
        Self::parse(w!("O:BAD:P(A;;GA;;;SY)(A;;GA;;;BA)"))
    }
    fn parse(text: windows_sys::core::PCWSTR) -> Res<Self> {
        let mut sd = null_mut();
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text,
                SDDL_REVISION_1,
                &mut sd,
                null_mut(),
            )
        } == 0
        {
            return Err(Fault::Permission);
        }
        Ok(Self(SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        }))
    }
    pub fn attrs(&self) -> &SECURITY_ATTRIBUTES {
        &self.0
    }
}
impl Drop for Security {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0.lpSecurityDescriptor);
        }
    }
}

/// SAFETY: sd comes from GetSecurityInfo or the Windows SDDL parser and
/// remains owned by the caller for the duration of this function.
pub unsafe fn verify(sd: PSECURITY_DESCRIPTOR, access: u32) -> Res<()> {
    let mut flags = 0;
    let (mut owner, mut acl, mut present) = (null_mut(), null_mut(), 0);
    if unsafe {
        IsValidSecurityDescriptor(sd) == 0
            || GetSecurityDescriptorOwner(sd, &mut owner, &mut 0) == 0
            || GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut 0) == 0
    } || present == 0
    {
        return Err(Fault::Permission);
    }
    if owner.is_null()
        || acl.is_null()
        || unsafe {
            IsWellKnownSid(owner, WinBuiltinAdministratorsSid) == 0
                || GetSecurityDescriptorControl(sd, &mut flags, &mut 0) == 0
                || flags & SE_DACL_PROTECTED == 0
                || IsValidAcl(acl) == 0
                || (*acl).AceCount != 2
        }
    {
        return Err(Fault::Permission);
    }
    let mut have = 0;
    for i in 0..2 {
        let mut p = null_mut();
        if unsafe { GetAce(acl, i, &mut p) } == 0 || p.is_null() {
            return Err(Fault::Permission);
        }
        let ace = p.cast::<ACCESS_ALLOWED_ACE>();
        let head = unsafe { (*ace).Header };
        if head.AceType != 0
            || head.AceFlags != 0
            || (head.AceSize as usize) < size_of::<ACCESS_ALLOWED_ACE>() + 8
        {
            return Err(Fault::Permission);
        }
        let sid = unsafe { addr_of!((*ace).SidStart).cast_mut().cast() };
        have |= if unsafe { IsWellKnownSid(sid, WinBuiltinAdministratorsSid) } != 0 {
            1
        } else if unsafe { IsWellKnownSid(sid, WinLocalSystemSid) } != 0 {
            2
        } else {
            return Err(Fault::Permission);
        };
        let mask = unsafe { (*ace).Mask };
        if mask != GENERIC_ALL && mask != access {
            return Err(Fault::Permission);
        }
    }
    if have != 3 {
        return Err(Fault::Permission);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_and_administrators_are_the_only_principals() {
        let file_all = 0x1f01ff;
        let key_all = 0xf003f;
        let policy = Security::new().unwrap();
        let check = |s: &Security, mask| unsafe { verify(s.attrs().lpSecurityDescriptor, mask) };
        assert_eq!(check(&policy, file_all), Ok(()));
        assert_eq!(check(&policy, key_all), Ok(()));
        let files = Security::parse(w!("O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)")).unwrap();
        assert_eq!(check(&files, file_all), Ok(()));
        assert_eq!(check(&files, key_all), Err(Fault::Permission));
        let keys = Security::parse(w!("O:BAD:P(A;;KA;;;BA)(A;;KA;;;SY)")).unwrap();
        assert_eq!(check(&keys, key_all), Ok(()));
        assert_eq!(check(&keys, file_all), Err(Fault::Permission));
        for invalid in [
            w!("O:BAD:(A;;GA;;;SY)(A;;GA;;;BA)"),
            w!("O:BUD:P(A;;GA;;;SY)(A;;GA;;;BA)"),
            w!("O:BAD:P(A;;GA;;;SY)(A;;GA;;;WD)"),
            w!("O:BAD:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GR;;;BU)"),
            w!("O:BAD:P(A;;GA;;;SY)(A;;GA;;;SY)"),
            w!("O:BAD:P(A;;GA;;;BA)"),
            w!("O:BAD:P(A;;GA;;;SY)(D;;GA;;;BA)"),
            w!("O:BAD:P(A;;GR;;;SY)(A;;GA;;;BA)"),
        ] {
            assert_eq!(
                check(&Security::parse(invalid).unwrap(), file_all),
                Err(Fault::Permission)
            );
        }
    }
}
