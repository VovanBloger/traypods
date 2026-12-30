//! Per-user opt-in. The Windows shortcut is the only source of truth.
//! No polling or updater writes. Both setup and the tray require an explicit choice.
use crate::com::{invoke, Object, Raw};
use crate::os::{self, Handle};
use alloc::{string::String, vec::Vec};
use core::ptr::{null, null_mut};
use windows_sys::{
    core::{w, GUID},
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::Com::{STREAM_SEEK_END, STREAM_SEEK_SET},
        UI::Shell::*,
    },
};

const LIMIT: usize = 64 * 1024;
const NAME: &str = "TrayPods.lnk";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    #[default]
    Off,
    On,
    Conflict,
    Unavailable,
}

struct Entry {
    path: Vec<u16>,
    exe: String,
}

impl Entry {
    fn for_user(create: bool) -> Option<Self> {
        let mut dir = [0u16; MAX_PATH as usize];
        // A fresh profile may not have a Startup folder yet. Looking at the
        // menu must not create one. The explicit opt-in may ask Shell to do so.
        let flags = CSIDL_STARTUP
            | if create {
                CSIDL_FLAG_CREATE
            } else {
                CSIDL_FLAG_DONT_VERIFY
            };
        if unsafe { SHGetFolderPathW(null_mut(), flags as i32, null_mut(), 0, dir.as_mut_ptr()) }
            != 0
        {
            return None;
        }
        Self::new(&os::text(&dir), os::executable()?)
    }

    fn new(dir: &str, exe: String) -> Option<Self> {
        // IShellLinkW::GetPath is bounded by MAX_PATH. Never compare a truncated path.
        if dir.is_empty() || exe.is_empty() || exe.encode_utf16().count() >= MAX_PATH as usize {
            return None;
        }
        let path = os::wide(&format!(r"{dir}\{NAME}"));
        (path.len() <= MAX_PATH as usize).then_some(Self { path, exe })
    }

    // Only operate on the one named shortcut. Never resolve, execute, overwrite,
    // or unlink a different target. Read and remove through the same locked handle.
    fn locked(&self, remove: bool) -> Result<Handle, State> {
        unsafe {
            let raw = CreateFileW(
                self.path.as_ptr(),
                GENERIC_READ | if remove { DELETE } else { 0 },
                FILE_SHARE_READ,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT,
                null_mut(),
            );
            let Some(file) = Handle::from(raw) else {
                return Err(
                    if matches!(GetLastError(), ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
                        State::Off
                    } else {
                        State::Unavailable
                    },
                );
            };
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            if GetFileInformationByHandle(file.0, &mut info) == 0 {
                return Err(State::Unavailable);
            }
            let n = info.nFileSizeLow;
            if info.dwFileAttributes
                & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE)
                != 0
                || info.nNumberOfLinks != 1
                || info.nFileSizeHigh != 0
                || n == 0
                || n as usize > LIMIT
            {
                return Err(State::Conflict);
            }
            let mut data = vec![0; n as usize];
            let mut got = 0;
            if ReadFile(file.0, data.as_mut_ptr(), n, &mut got, null_mut()) == 0 || got != n {
                return Err(State::Unavailable);
            }
            if !belongs(&data, &self.exe) {
                return Err(State::Conflict);
            }
            Ok(file)
        }
    }

    fn inspect(&self, remove: bool) -> State {
        match self.locked(remove) {
            Err(state) => state,
            Ok(_) if !remove => State::On,
            Ok(file) if discard(&file) => State::Off,
            _ => State::Unavailable,
        }
    }

    // Called only after the relocated tray answered. Pin the checked original
    // until the new link exists. A missing shortcut stays missing. Never
    // replace another app's file, even if it appears during the switch.
    fn redirect(&self, exe: &str, ticket: u64) -> bool {
        let old = match self.locked(true) {
            Err(State::Off) => return true,
            Err(_) => return false,
            Ok(file) => file,
        };
        let next = Self {
            path: self.path.clone(),
            exe: exe.into(),
        };
        let backup = os::wide(&format!("{}.{ticket}.tmp", os::text(&self.path)));
        if !rename(&old, &backup) {
            return false;
        }
        if next.enable() {
            discard(&old);
            return true;
        }
        rename(&old, &self.path);
        false
    }

    fn enable(&self) -> bool {
        let Some(bytes) = shortcut(&self.exe) else {
            return false;
        };
        if !belongs(&bytes, &self.exe) {
            return false;
        }
        unsafe {
            let Some(file) = Handle::from(CreateFileW(
                self.path.as_ptr(),
                GENERIC_WRITE | DELETE,
                0,
                null(),
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            )) else {
                return false;
            };
            let mut n = 0;
            if WriteFile(
                file.0,
                bytes.as_ptr(),
                bytes.len() as u32,
                &mut n,
                null_mut(),
            ) == 0
                || n as usize != bytes.len()
                || FlushFileBuffers(file.0) == 0
            {
                discard(&file);
                return false;
            }
        }
        true
    }

    fn change(&self, shown: State) -> State {
        match shown {
            State::Off if self.enable() => self.inspect(false),
            State::On => self.inspect(true),
            State::Conflict | State::Unavailable => shown,
            _ => State::Unavailable,
        }
    }
}

// Move that handle only, on the same volume, with ReplaceIfExists = false.
fn rename(file: &Handle, name: &[u16]) -> bool {
    let Some(name) = name.strip_suffix(&[0]) else {
        return false;
    };
    if name.is_empty() || name.len() >= MAX_PATH as usize {
        return false;
    }
    #[repr(C)]
    struct Rename {
        header: FILE_RENAME_INFO,
        tail: [u16; MAX_PATH as usize],
    }
    let mut data = Rename {
        header: FILE_RENAME_INFO::default(),
        tail: [0; MAX_PATH as usize],
    };
    data.header.FileNameLength = size_of_val(name) as u32;
    let ptr = core::ptr::addr_of_mut!(data).cast::<u8>();
    unsafe {
        let out = ptr
            .add(core::mem::offset_of!(FILE_RENAME_INFO, FileName))
            .cast::<u16>();
        core::ptr::copy_nonoverlapping(name.as_ptr(), out, name.len());
        SetFileInformationByHandle(file.0, FileRenameInfo, ptr.cast(), os::bytes::<Rename>()) != 0
    }
}

pub(crate) fn redirect(exe: &str, ticket: u64) -> bool {
    #[cfg(test)]
    {
        let _ = (exe, ticket);
        false
    }
    #[cfg(not(test))]
    Entry::for_user(false).is_some_and(|entry| entry.redirect(exe, ticket))
}

pub(crate) fn discard(file: &Handle) -> bool {
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            file.0,
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            os::bytes::<FILE_DISPOSITION_INFO>(),
        ) != 0
    }
}

// Use the Shell's native .lnk codec in memory. IPersistStream lets the file
// operations above enforce CREATE_NEW and prevents a path swap during removal.
fn link(data: &[u8]) -> Option<(Object, Object, Object)> {
    let l = Object::create(
        0x00021401_0000_0000_c000_000000000046,
        0x000214f9_0000_0000_c000_000000000046,
    )?;
    let mut raw = null_mut();
    let iid = GUID::from_u128(0x00000109_0000_0000_c000_000000000046);
    unsafe {
        let hr = invoke!(l,0,*const GUID=>&iid,*mut Raw=>&mut raw);
        let persist = Object::owned(hr, raw)?;
        let stream = Object::owned(
            0,
            SHCreateMemStream(
                if data.is_empty() {
                    null()
                } else {
                    data.as_ptr()
                },
                data.len() as u32,
            ),
        )?;
        Some((l, persist, stream))
    }
}

fn belongs(data: &[u8], exe: &str) -> bool {
    let Some((l, persist, stream)) = link(data) else {
        return false;
    };
    let mut path = [0u16; MAX_PATH as usize];
    let mut args = [0u16; 64];
    unsafe {
        // IPersistStream::Load, IShellLinkW::GetPath and GetArguments.
        invoke!(persist,5,Raw=>stream.0) == 0
            && invoke!(l,3,*mut u16=>path.as_mut_ptr(),i32=>path.len() as i32,*mut WIN32_FIND_DATAW=>null_mut(),u32=>SLGP_RAWPATH as u32)
                == 0
            && os::text(&path).eq_ignore_ascii_case(exe)
            && invoke!(l,10,*mut u16=>args.as_mut_ptr(),i32=>args.len() as i32) == 0
            && os::text(&args).trim() == "--tray"
    }
}

fn shortcut(exe: &str) -> Option<Vec<u8>> {
    let (l, persist, stream) = link(&[])?;
    let (dir, _) = exe.rsplit_once('\\')?;
    let dir = if dir.ends_with(':') {
        &exe[..dir.len() + 1]
    } else {
        dir
    };
    unsafe {
        // IShellLinkW::SetPath, SetArguments, SetWorkingDirectory, IPersistStream::Save.
        if invoke!(l,20,*const u16=>os::wide(exe).as_ptr()) < 0
            || invoke!(l,11,*const u16=>w!("--tray")) < 0
            || invoke!(l,9,*const u16=>os::wide(dir).as_ptr()) < 0
            || invoke!(persist,6,Raw=>stream.0,i32=>1) < 0
        {
            return None;
        }
        let mut size = 0u64;
        if invoke!(stream,5,i64=>0,u32=>STREAM_SEEK_END,*mut u64=>&mut size) < 0
            || size == 0
            || size > LIMIT as u64
            || invoke!(stream,5,i64=>0,u32=>STREAM_SEEK_SET,*mut u64=>null_mut()) < 0
        {
            return None;
        }
        let mut out = vec![0; size as usize];
        let mut read = 0;
        (invoke!(stream,3,*mut u8=>out.as_mut_ptr(),u32=>size as u32,*mut u32=>&mut read) == 0
            && read as u64 == size)
            .then_some(out)
    }
}

// Setup is still running from the download. Target the verified new tray,
// never the launcher. Creation is exclusive even if another link just appeared.
#[cfg(not(feature = "models-local"))]
pub(crate) fn opt_in(exe: &str) -> bool {
    #[cfg(test)]
    {
        let _ = exe;
        false
    }
    #[cfg(not(test))]
    {
        let Some(mut link) = Entry::for_user(true) else {
            return false;
        };
        if exe.encode_utf16().count() >= MAX_PATH as usize {
            return false;
        }
        link.exe = exe.into();
        link.change(State::Off) == State::On
    }
}

pub(crate) fn current() -> State {
    Entry::for_user(false).map_or(State::Unavailable, |entry| entry.inspect(false))
}

pub(crate) fn change(shown: State) -> State {
    // A test build can exercise Entry::change only against an isolated folder.
    #[cfg(test)]
    {
        let _ = shown;
        State::Unavailable
    }
    #[cfg(not(test))]
    {
        Entry::for_user(shown == State::Off).map_or(State::Unavailable, |entry| entry.change(shown))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicU32, Ordering};
    use std::{fs, os::windows::fs::OpenOptionsExt, path::PathBuf};

    // Never create, remove or execute anything in the signed-in user's Startup folder.
    fn fixture(test: impl FnOnce(&Entry, &std::path::Path)) {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let _sta = crate::audio::Apartment::enter().unwrap();
        let dir = std::env::temp_dir().join(format!(
            "TrayPods проба-{}-{}-{}",
            std::process::id(),
            os::clock(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("Наушники TrayPods.exe");
        fs::write(&exe, b"test only").unwrap();
        let entry = Entry::new(dir.to_str().unwrap(), exe.to_str().unwrap().into()).unwrap();
        assert_eq!(entry.inspect(false), State::Off);
        let file = dir.join(NAME);
        test(&entry, &file);
        if file.exists() {
            fs::remove_file(&file).unwrap();
        }
        fs::remove_file(&exe).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn relocation_retargets_only_our_enabled_link() {
        fixture(|entry, file| {
            let path = file.with_file_name("Перенесённая копия.exe");
            fs::write(&path, b"fixture").unwrap();
            let next = Entry::new(
                file.parent().unwrap().to_str().unwrap(),
                path.to_str().unwrap().into(),
            )
            .unwrap();
            assert!(entry.redirect(&next.exe, 18));
            assert!(!file.exists());
            assert!(entry.enable());
            let link = fs::read(file).unwrap();
            let busy = file.with_extension("lnk.18.tmp");
            fs::write(&busy, b"not ours").unwrap();
            assert!(!entry.redirect(&next.exe, 18));
            assert_eq!(fs::read(file).unwrap(), link);
            assert_eq!(fs::read(&busy).unwrap(), b"not ours");
            fs::remove_file(&busy).unwrap();
            assert!(!next.redirect(&entry.exe, 18));
            assert_eq!(fs::read(file).unwrap(), link);
            assert!(entry.redirect(&next.exe, 18));
            assert_eq!(entry.inspect(false), State::Conflict);
            assert_eq!(next.inspect(false), State::On);
            assert!(!busy.exists());
            assert!(next.redirect(&entry.exe, 19));
            assert_eq!(entry.inspect(false), State::On);
            fs::remove_file(path).unwrap();
        });
    }

    #[test]
    fn opt_in_survives_an_update_and_can_be_removed() {
        fixture(|entry, file| {
            assert!(!file.exists());
            assert_eq!(entry.change(State::Off), State::On);
            let bytes = fs::read(file).unwrap();
            assert!(belongs(&bytes, &entry.exe));
            assert!(bytes.windows(12).any(|s| s == b"-\0-\0t\0r\0a\0y\0"));
            fs::write(&entry.exe, b"updated file").unwrap();
            assert_eq!(entry.inspect(false), State::On);
            assert_eq!(entry.change(State::On), State::Off);
            assert!(!file.exists());
            assert_eq!(entry.inspect(false), State::Off);
        });
    }
    #[test]
    fn a_different_program_is_never_replaced_or_removed() {
        fixture(|entry, file| {
            let bytes = shortcut(&os::executable().unwrap()).unwrap();
            fs::write(file, &bytes).unwrap();
            assert_eq!(entry.inspect(false), State::Conflict);
            assert_eq!(entry.change(State::On), State::Conflict);
            assert_ne!(entry.change(State::Off), State::On);
            assert_eq!(fs::read(file).unwrap(), bytes);
        });
    }
    #[test]
    fn unexpected_arguments_are_preserved() {
        fixture(|entry, file| {
            let mut bytes = shortcut(&entry.exe).unwrap();
            let pos = bytes
                .windows(12)
                .position(|s| s == b"-\0-\0t\0r\0a\0y\0")
                .unwrap();
            bytes[pos + 4] = b'p';
            fs::write(file, &bytes).unwrap();
            assert_eq!(entry.change(State::On), State::Conflict);
            assert_eq!(fs::read(file).unwrap(), bytes);
        });
    }
    #[test]
    fn invalid_or_oversized_files_are_preserved() {
        fixture(|entry, file| {
            for bytes in [vec![], vec![0x41; 64], vec![0; LIMIT + 1]] {
                fs::write(file, &bytes).unwrap();
                assert_eq!(entry.inspect(false), State::Conflict);
                assert_eq!(entry.change(State::On), State::Conflict);
                assert_eq!(fs::read(file).unwrap(), bytes);
            }
        });
    }
    #[test]
    fn locked_or_aliased_shortcut_is_preserved() {
        fixture(|entry, file| {
            assert_eq!(entry.change(State::Off), State::On);
            let lock = fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(file)
                .unwrap();
            assert_eq!(entry.change(State::On), State::Unavailable);
            drop(lock);
            let other = PathBuf::from(&entry.exe).with_extension("other");
            fs::hard_link(file, &other).unwrap();
            assert_eq!(entry.change(State::On), State::Conflict);
            fs::remove_file(other).unwrap();
            assert_eq!(entry.inspect(false), State::On);
        });
    }
    #[test]
    fn inspecting_a_missing_directory_does_not_create_it() {
        fixture(|entry, file| {
            let empty = file.parent().unwrap().join("No Startup");
            let missing = Entry::new(empty.to_str().unwrap(), entry.exe.clone()).unwrap();
            assert_eq!(missing.inspect(false), State::Off);
            assert!(!empty.exists());
        });
    }
    #[test]
    fn truncated_targets_are_never_used() {
        assert!(Entry::new("", "TrayPods.exe".into()).is_none());
        assert!(Entry::new("C:\\folder", "x".repeat(MAX_PATH as usize)).is_none());
        assert!(Entry::new(&"x".repeat(MAX_PATH as usize), "C:\\app.exe".into()).is_none());
    }
}
