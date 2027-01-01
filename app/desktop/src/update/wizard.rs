//! Only a user click may start this job. Never launch the setup with elevation.
//! Keep the verified local copy for recovery even without internet.
use super::{
    install::{destination, launch, regular, Temporary},
    manifest::{hash, unhex},
    web, Failure,
};
use core::ptr::null_mut;
use windows_sys::Win32::Storage::FileSystem::{ReadFile, FILE_SHARE_READ};

pub(super) const VERSION: &str = "0.1.20";
const SIZE: usize = 386560;
const PIN: &str = "39c73ab0b40d2a8edc4fbe2e806da1a4be6cc6b3406fb916933286b2afe9420e";
fn valid(data: &[u8]) -> bool {
    data.len() == SIZE && hash(data).is_some_and(|digest| Some(digest) == unhex(PIN))
}
fn checked(
    path: &str,
    fetch: impl FnOnce() -> Option<alloc::vec::Vec<u8>>,
    run: impl FnOnce(&str) -> bool,
) -> Result<(), Failure> {
    let locked = if let Some(existing) = regular(path, FILE_SHARE_READ) {
        existing
    } else {
        let data = fetch().ok_or(Failure::Network)?;
        if !valid(&data) {
            return Err(Failure::Authenticity);
        }
        Temporary::save(path.into(), &data)
            .ok_or(Failure::Folder)?
            .keep();
        regular(path, FILE_SHARE_READ).ok_or(Failure::Folder)?
    };
    // Recheck local bytes under a no-write/no-delete handle through CreateProcess.
    let mut buf = vec![0u8; SIZE + 1];
    let mut read = 0;
    if unsafe {
        ReadFile(
            locked.0,
            buf.as_mut_ptr(),
            buf.len() as u32,
            &mut read,
            null_mut(),
        )
    } == 0
        || !valid(&buf[..read as usize])
    {
        return Err(Failure::Authenticity);
    }
    if !run(path) {
        return Err(Failure::Folder);
    }
    drop(locked);
    Ok(())
}
pub(super) fn open(language: &str) -> Result<(), Failure> {
    let exe = destination().ok_or(Failure::Folder)?;
    let (folder, _) = exe.rsplit_once('\\').ok_or(Failure::Folder)?;
    let path = format!(r"{folder}\TrayPods-AirPods-{VERSION}.exe");
    checked(
        &path,
        || web::wizard(SIZE),
        |file| launch(file, language).is_some(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_or_wrong_payload_never_runs() {
        let p = std::env::temp_dir().join(format!("TrayPodsSetup-{}-bad.test", std::process::id()));
        let path = p.to_str().unwrap();
        assert_eq!(checked(path, || None, |_| panic!()), Err(Failure::Network));
        for n in [0, SIZE - 1, SIZE, SIZE + 1] {
            assert_eq!(
                checked(path, || Some(vec![0; n]), |_| panic!()),
                Err(Failure::Authenticity)
            );
        }
        assert!(!p.exists());
    }
    #[test]
    fn pinned_payload_and_cache_are_verified_without_execution() {
        let Some(source) = std::env::var_os("TRAYPODS_SETUP_FIXTURE") else {
            return;
        };
        let bytes = std::fs::read(source).unwrap();
        assert!(valid(&bytes));
        let p =
            std::env::temp_dir().join(format!("TrayPodsSetup-{}-good.test", std::process::id()));
        let path = p.to_str().unwrap();
        assert_eq!(
            checked(
                path,
                || Some(bytes),
                |f| std::fs::OpenOptions::new().write(true).open(f).is_err()
            ),
            Ok(())
        );
        assert_eq!(checked(path, || panic!(), |_| true), Ok(()));
        std::fs::write(&p, b"changed").unwrap();
        assert_eq!(
            checked(path, || panic!(), |_| panic!()),
            Err(Failure::Authenticity)
        );
        std::fs::remove_file(p).unwrap();
    }
}
