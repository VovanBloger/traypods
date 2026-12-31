//! Verify a catalog and both members against those explicit local files.
//! This does not add a catalog, install a certificate or publish a driver.
use crate::pack::PARTS;
use alloc::{string::String, vec::Vec};
use core::ptr::{null, null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{CloseHandle, GetLastError, INVALID_HANDLE_VALUE},
        Security::{Cryptography::Catalog::*, WinTrust::*},
        Storage::FileSystem::*,
    },
};

fn check(choice: u32, info: WINTRUST_DATA_0) -> Result<(), u32> {
    let mut params = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        dwUnionChoice: choice,
        Anonymous: info,
        dwStateAction: WTD_STATEACTION_VERIFY,
        // Offline inspection on the bench. Native deployment uses Windows'
        // normal trust policy and SetupAPI still enforces driver signatures.
        dwProvFlags: if cfg!(feature = "bench") {
            WTD_CACHE_ONLY_URL_RETRIEVAL
        } else {
            0
        },
        ..Default::default()
    };
    let mut policy = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let rc = unsafe { WinVerifyTrust(INVALID_HANDLE_VALUE, &mut policy, (&raw mut params).cast()) };
    params.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        WinVerifyTrust(INVALID_HANDLE_VALUE, &mut policy, (&raw mut params).cast());
    }
    if rc == 0 {
        Ok(())
    } else {
        Err(rc as u32)
    }
}
struct Context(isize);
impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            CryptCATAdminReleaseContext(self.0, 0);
        }
    }
}
fn member(catalog: &[u16], file: &[u16]) -> Result<(), u32> {
    let mut admin = 0;
    if unsafe {
        CryptCATAdminAcquireContext2(&mut admin, &DRIVER_ACTION_VERIFY, w!("SHA256"), null(), 0)
    } == 0
    {
        return Err(unsafe { GetLastError() });
    }
    let admin = Context(admin);
    let h = unsafe {
        CreateFileW(
            file.as_ptr(),
            FILE_GENERIC_READ,
            FILE_SHARE_READ,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(unsafe { GetLastError() });
    }
    let mut hash = [0u8; 32];
    let mut n = 32;
    let result = (|| {
        if unsafe { CryptCATAdminCalcHashFromFileHandle2(admin.0, h, &mut n, hash.as_mut_ptr(), 0) }
            == 0
            || n != 32
        {
            return Err(unsafe { GetLastError() });
        }
        let mut tag = [0u16; 65];
        let hex = b"0123456789ABCDEF";
        for (dst, byte) in tag.as_chunks_mut::<2>().0.iter_mut().zip(hash) {
            dst[0] = hex[(byte >> 4) as usize].into();
            dst[1] = hex[(byte & 15) as usize].into();
        }
        let mut ci = WINTRUST_CATALOG_INFO {
            cbStruct: size_of::<WINTRUST_CATALOG_INFO>() as u32,
            pcwszCatalogFilePath: catalog.as_ptr(),
            pcwszMemberTag: tag.as_ptr(),
            pcwszMemberFilePath: file.as_ptr(),
            hMemberFile: h,
            pbCalculatedFileHash: hash.as_mut_ptr(),
            cbCalculatedFileHash: n,
            hCatAdmin: admin.0,
            ..Default::default()
        };
        check(WTD_CHOICE_CATALOG, WINTRUST_DATA_0 { pCatalog: &mut ci })
    })();
    unsafe {
        CloseHandle(h);
    }
    result
}
pub fn set(dir: &str, base: usize) -> Result<(), (usize, u32)> {
    let path = |i: usize| -> Vec<u16> {
        let mut p = String::from(dir);
        p.push('\\');
        p.push_str(PARTS[i].name);
        p.encode_utf16().chain([0]).collect()
    };
    let cat = path(base);
    let mut cf = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: cat.as_ptr(),
        ..Default::default()
    };
    check(WTD_CHOICE_FILE, WINTRUST_DATA_0 { pFile: &mut cf }).map_err(|code| (base, code))?;
    for i in base + 1..=base + 2 {
        member(&cat, &path(i)).map_err(|code| (i, code))?;
    }
    Ok(())
}

#[cfg(all(test, feature = "bundle"))]
mod tests {
    use super::*;
    use crate::pack::{Package, PACKED};
    use std::{fs, process};
    // Ordinary files in the test directory only. No service EXE on disk.
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            for part in &PARTS[..6] {
                let _ = fs::remove_file(self.0.join(part.name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }
    #[test]
    fn offline_windows_verifies_real_catalogs_both_members_and_rejects_tampering() {
        let path = std::env::temp_dir().join(format!("TrayPods-verify-{}", process::id()));
        fs::create_dir(&path).unwrap();
        let scratch = Scratch(path);
        let folder = scratch.0.to_str().unwrap();
        let src = Package::decode(PACKED).unwrap();
        for (i, part) in PARTS.iter().enumerate().take(6) {
            fs::write(scratch.0.join(part.name), src.at(i)).unwrap();
        }
        for base in [0, 3] {
            if let Err((n, c)) = set(folder, base) {
                panic!("{} failed HRESULT 0x{c:08X}", PARTS[n].name);
            }
            for (id, part) in PARTS.iter().enumerate().skip(base).take(3) {
                let path = scratch.0.join(part.name);
                let mut copy = src.at(id).to_vec();
                let n = if id == base { 40 } else { copy.len() / 2 };
                copy[n] ^= 1;
                fs::write(&path, &copy).unwrap();
                assert!(set(folder, base).is_err(), "accepted {}", part.name);
                fs::write(&path, src.at(id)).unwrap();
            }
            assert!(set(folder, base).is_ok());
        }
    }
}
