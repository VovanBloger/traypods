//! The same storage and signature routines as the native profile, under
//! a fresh temporary directory. Never resolve Program Files. The scratch
//! files inherit the test user's ACL, not the native administrator ACL.
use crate::{
    bench::{ID, PLAN},
    digest::sha,
    engine::{Fault, Res},
    pack::{Package, HOST, PACKED, PARTS},
    receipt::{Phase, Receipt},
};
use std::{
    fs,
    path::{Path, PathBuf},
    process,
};
#[path = "common.rs"]
mod common;
use common::{text, wide, Handle};
#[path = "storage.rs"]
mod files;
use files::Home;

thread_local! {
    static SCRATCH:PathBuf=std::env::temp_dir().join(format!(
        "TrayPods тест-{}-{:?}",process::id(),std::thread::current().id()
    ));
}
fn scratch() -> PathBuf {
    SCRATCH.with(Clone::clone)
}
fn root() -> Res<String> {
    scratch()
        .join("test")
        .into_os_string()
        .into_string()
        .map_err(|_| Fault::Files)
}
mod security {
    use super::{Fault, Res};
    use windows_sys::Win32::{Foundation::HANDLE, Security::SECURITY_ATTRIBUTES};
    pub struct Security(SECURITY_ATTRIBUTES);
    impl Security {
        pub fn new() -> Res<Self> {
            Ok(Self(SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                ..Default::default()
            }))
        }
        pub fn attrs(&self) -> &SECURITY_ATTRIBUTES {
            &self.0
        }
    }
    pub fn private_file(h: HANDLE) -> Res<()> {
        if h.is_null() {
            return Err(Fault::Files);
        }
        Ok(())
    }
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        // Only names manufactured by these tests, never recurse.
        let dir = self.0.join("test");
        for part in PARTS {
            let _ = fs::remove_file(dir.join(part.name));
        }
        for name in [
            "Transaction.new",
            "Transaction.bin",
            "Payload.new",
            "foreign.test",
            "alias.test",
        ] {
            let _ = fs::remove_file(dir.join(name));
        }
        let _ = fs::remove_dir(dir);
        let _ = fs::remove_dir(&self.0);
    }
}
fn init() -> (Scratch, Home, Receipt) {
    let path = scratch();
    fs::create_dir(&path).unwrap();
    let s = Scratch(path);
    let mut h = Home::open().unwrap();
    assert_eq!(h.receipt(), Ok(None));
    let r = Receipt::begin(ID, sha(PLAN).unwrap());
    h.write(None, Some(r)).unwrap();
    assert_eq!(h.receipt(), Ok(Some(r)));
    (s, h, r)
}
#[test]
fn real_extraction_catalogs_and_cleanup_without_execution() {
    let (_s, mut h, r) = init();
    let p = Package::decode(PACKED).unwrap();
    h.extract(&p).unwrap();
    for (i, part) in PARTS.iter().enumerate() {
        let file = Path::new(&h.path).join(part.name);
        assert_eq!(fs::read(file).unwrap(), p.at(i));
    }
    h.clean(false).unwrap();
    for i in 0..HOST {
        assert!(!Path::new(&h.file(i)).exists())
    }
    assert_eq!(h.host(), Ok(h.file(HOST)));
    let path = h.path.clone();
    h.clean(true).unwrap();
    h.clean(true).unwrap();
    h.write(Some(r), None).unwrap();
    assert!(!Path::new(&path).exists());
    assert_eq!(Home::open().unwrap().receipt(), Ok(None));
}
#[test]
fn durable_replace_reopens_and_checks_previous_bytes() {
    let (_s, mut h, r) = init();
    let path = PathBuf::from(&h.path);
    fs::write(path.join("Transaction.new"), b"partial").unwrap();
    let next = Receipt {
        phase: Phase::Returning,
        ..r
    };
    h.write(Some(r), Some(next)).unwrap();
    drop(h);
    assert!(!path.join("Transaction.new").exists());
    let mut reopened = Home::open().unwrap();
    assert_eq!(reopened.receipt(), Ok(Some(next)));
    assert_eq!(reopened.write(Some(r), None), Err(Fault::Journal));
    let journal = path.join("Transaction.bin");
    fs::write(&journal, b"broken").unwrap();
    assert_eq!(reopened.write(Some(next), None), Err(Fault::Journal));
    assert_eq!(fs::read(&journal).unwrap(), b"broken");
}
#[test]
fn unrelated_file_blocks_final_removal_without_losing_receipt() {
    let (_s, mut h, r) = init();
    let copy = Path::new(&h.path).join("foreign.test");
    fs::write(&copy, b"unchanged").unwrap();
    assert_eq!(h.write(Some(r), None), Err(Fault::Conflict));
    assert_eq!(h.receipt(), Ok(Some(r)));
    assert_eq!(fs::read(&copy).unwrap(), b"unchanged");
    fs::remove_file(copy).unwrap();
    h.write(Some(r), None).unwrap();
}
#[test]
fn changed_service_and_second_file_link_are_preserved() {
    let (_s, h, r) = init();
    let path = h.file(HOST);
    let link = Path::new(&h.path).join("alias.test");
    fs::write(&path, b"another service").unwrap();
    assert_eq!(h.clean(true), Err(Fault::Conflict));
    assert_eq!(fs::read(&path).unwrap(), b"another service");
    let payload = Package::decode(PACKED).unwrap();
    fs::write(&path, payload.at(HOST)).unwrap();
    fs::hard_link(&path, &link).unwrap();
    assert_eq!(h.clean(true), Err(Fault::Files));
    assert_eq!(fs::read(&link).unwrap(), payload.at(HOST));
    assert_eq!(h.receipt(), Ok(Some(r)));
    fs::remove_file(link).unwrap();
    h.clean(true).unwrap();
}
#[test]
fn extraction_never_overwrites_a_preexisting_part() {
    let (_s, h, r) = init();
    let part = h.file(0);
    fs::write(&part, b"unexpected").unwrap();
    let payload = Package::decode(PACKED).unwrap();
    assert_eq!(h.extract(&payload), Err(Fault::Files));
    assert_eq!(h.clean(true), Err(Fault::Conflict));
    assert_eq!(fs::read(&part).unwrap(), b"unexpected");
    assert!(!Path::new(&h.path).join("Payload.new").exists());
    assert_eq!(h.receipt(), Ok(Some(r)));
}

#[test]
fn busy_directory_never_costs_the_last_receipt() {
    use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};
    let (_s, mut h, r) = init();
    let raw = unsafe {
        CreateFileW(
            wide(&h.path).as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            core::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            core::ptr::null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        assert_eq!(unsafe { GetLastError() }, ERROR_SHARING_VIOLATION);
        assert_eq!(h.receipt(), Ok(Some(r)));
    } else {
        let observer = Handle::new(raw).unwrap();
        assert_eq!(h.write(Some(r), None), Err(Fault::Files));
        drop(observer);
        drop(h);
        h = Home::open().unwrap();
        assert_eq!(h.receipt(), Ok(Some(r)));
    }
    h.write(Some(r), None).unwrap();
}
