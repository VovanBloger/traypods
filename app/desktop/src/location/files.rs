//! Only named application files enter a new or empty local folder. Keep its
//! ancestors pinned and never recursively remove a user-selected directory.
use super::Error;
use crate::{
    catalog, library,
    os::{self, wide, Handle},
    startup,
    update::{self, install},
};
use alloc::{string::String, vec::Vec};
use core::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
};

const MAX_FILE: usize = 8 * 1024 * 1024;
const EXE: &str = "TrayPods.exe";
const CACHE: &str = "Models";
const LIMIT: usize = 64 * 1024;
const UNSAFE: u32 = FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE;

pub(super) fn valid(path: &str) -> bool {
    let s = path.as_bytes();
    s.len() >= 3
        && s[0].is_ascii_alphabetic()
        && &s[1..3] == b":\\"
        && !path[3..].contains([':', '/', '*', '?', '"', '<', '>', '|', '\0'])
        && !path.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        && (s.len() == 3
            || path[3..]
                .split('\\')
                .all(|part| !part.is_empty() && !part.ends_with([' ', '.'])))
        && matches!(
            unsafe { GetDriveTypeW(wide(&path[..3]).as_ptr()) },
            DRIVE_FIXED | DRIVE_REMOVABLE
        )
}

fn directory(path: &str) -> Option<Handle> {
    unsafe {
        let h = Handle::from(CreateFileW(
            wide(path).as_ptr(),
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            null_mut(),
        ))?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        (GetFileInformationByHandle(h.0, &mut info) != 0
            && info.dwFileAttributes & (UNSAFE | FILE_ATTRIBUTE_DIRECTORY)
                == FILE_ATTRIBUTE_DIRECTORY)
            .then_some(h)
    }
}

fn pin(dir: &str) -> Result<Vec<Handle>, Error> {
    if !valid(dir) {
        return Err(Error::Path);
    }
    let mut guards = Vec::new();
    for (i, _) in dir.match_indices('\\').skip(1) {
        guards.push(directory(&dir[..i]).ok_or(Error::Path)?);
    }
    if dir.len() > 3 {
        guards.push(directory(dir).ok_or(Error::Path)?);
    }
    Ok(guards)
}

fn empty(dir: &str) -> Result<bool, Error> {
    let mut entry = WIN32_FIND_DATAW::default();
    unsafe {
        let find = FindFirstFileW(wide(&format!("{dir}\\*")).as_ptr(), &mut entry);
        if find == INVALID_HANDLE_VALUE {
            return if GetLastError() == ERROR_FILE_NOT_FOUND {
                Ok(true)
            } else {
                Err(Error::Access)
            };
        }
        let result = loop {
            if !matches!(os::text(&entry.cFileName).as_str(), "." | "..") {
                break Ok(false);
            }
            if FindNextFileW(find, &mut entry) == 0 {
                break if GetLastError() == ERROR_NO_MORE_FILES {
                    Ok(true)
                } else {
                    Err(Error::Access)
                };
            }
        };
        FindClose(find);
        result
    }
}

fn check(exe: &str, dir: &str) -> Result<(), Error> {
    let (from, _) = exe.rsplit_once('\\').ok_or(Error::Source)?;
    let key = dir.to_lowercase();
    let src = from.to_lowercase();
    if key == src {
        return Err(Error::Same);
    }
    let models = format!("{src}\\models");
    if !valid(dir)
        || key == models
        || key.starts_with(&format!("{models}\\"))
        || dir.encode_utf16().count() + 80 >= MAX_PATH as usize
    {
        return Err(Error::Path);
    }
    Ok(())
}

// Use a selected empty directory verbatim. In a populated parent keep the
// install together in a TrayPods child. Never create TrayPods\TrayPods.
pub(super) fn target(exe: &str, selected: &str) -> Result<String, Error> {
    let _guards = pin(selected)?;
    check(exe, selected)?;
    let leaf = selected.rsplit('\\').next().ok_or(Error::Path)?;
    let dir = if selected.len() > 3 && (leaf.eq_ignore_ascii_case("TrayPods") || empty(selected)?) {
        selected.into()
    } else {
        format!("{}\\TrayPods", selected.trim_end_matches('\\'))
    };
    check(exe, &dir)?;
    if unsafe { GetFileAttributesW(wide(&dir).as_ptr()) } != INVALID_FILE_ATTRIBUTES {
        let _dest = directory(&dir).ok_or(Error::Path)?;
        if !empty(&dir)? {
            return Err(Error::Occupied);
        }
    } else if unsafe { GetLastError() } != ERROR_FILE_NOT_FOUND {
        return Err(Error::Access);
    }
    Ok(dir)
}

fn bytes(file: &Handle, max: usize) -> Option<Vec<u8>> {
    let mut len = 0i64;
    let mut n = 0;
    unsafe {
        if GetFileSizeEx(file.0, &mut len) == 0 || !(0..=max as i64).contains(&len) {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        if ReadFile(file.0, buf.as_mut_ptr(), len as u32, &mut n, null_mut()) == 0
            || n as i64 != len
        {
            return None;
        }
        Some(buf)
    }
}

struct Saved {
    path: String,
    hash: [u8; 32],
}
impl Saved {
    fn verified(&self, access: u32) -> Option<Handle> {
        let file = install::open_file(&self.path, FILE_SHARE_READ, GENERIC_READ | access)?;
        (update::hash(&bytes(&file, MAX_FILE)?)? == self.hash).then_some(file)
    }
}

pub(super) struct Files {
    dir: String,
    guards: Vec<Handle>,
    created_dir: bool,
    created_cache: bool,
    saved: Vec<Saved>,
    committed: bool,
}

impl Files {
    fn create(exe: &str, dir: String) -> Result<Self, Error> {
        check(exe, &dir)?;
        let parent = dir.rsplit_once('\\').ok_or(Error::Path)?.0;
        let guards = pin(if parent.len() == 2 { &dir[..3] } else { parent })?;
        let created_dir = unsafe { CreateDirectoryW(wide(&dir).as_ptr(), null()) != 0 };
        if !created_dir && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            return Err(Error::Access);
        }
        let mut files = Self {
            dir,
            guards,
            created_dir,
            created_cache: false,
            saved: Vec::new(),
            committed: false,
        };
        files.guards.push(directory(&files.dir).ok_or(Error::Path)?);
        if !empty(&files.dir)? {
            return Err(Error::Occupied);
        }
        Ok(files)
    }

    fn save(&mut self, name: &str, data: &[u8]) -> Option<()> {
        let path = format!("{}\\{name}", self.dir);
        if path.encode_utf16().count() >= MAX_PATH as usize {
            return None;
        }
        let hash = update::hash(data)?;
        let path = install::Temporary::save(path, data)?.keep();
        self.saved.push(Saved { path, hash });
        self.saved.last()?.verified(0)?;
        Some(())
    }

    fn cache(&mut self, name: &str, bytes: &[u8]) -> Option<()> {
        if !self.created_cache {
            let path = format!("{}\\{CACHE}", self.dir);
            if unsafe { CreateDirectoryW(wide(&path).as_ptr(), null()) } == 0 {
                return None;
            }
            self.created_cache = true;
            self.guards.push(directory(&path)?);
        }
        self.save(&format!("{CACHE}\\{name}"), bytes)
    }

    // A fresh install never imports profiles from a download folder. Keep
    // the same checked copy and rollback policy as a move from the tray.
    #[cfg(not(feature = "models-local"))]
    pub(super) fn install(exe: &str, dir: String) -> Result<Self, Error> {
        let mut next = Self::create(exe, dir)?;
        next.save(
            crate::prefs::FILE,
            crate::prefs::Settings::default().encode().as_bytes(),
        )
        .ok_or(Error::Access)?;
        next.copy_exe(exe)
    }

    pub(super) fn prepare(exe: &str, dir: String) -> Result<Self, Error> {
        let base = exe.rsplit_once('\\').ok_or(Error::Source)?.0;
        let mut next = Self::create(exe, dir)?;
        for name in ["TrayPods.ini", "Mini2.ini"] {
            let path = format!("{base}\\{name}");
            if unsafe { GetFileAttributesW(wide(&path).as_ptr()) } == INVALID_FILE_ATTRIBUTES
                && unsafe { GetLastError() } == ERROR_FILE_NOT_FOUND
            {
                continue;
            }
            let h = install::regular(&path, FILE_SHARE_READ).ok_or(Error::Source)?;
            let data = bytes(&h, LIMIT).ok_or(Error::Source)?;
            next.save(name, &data).ok_or(Error::Access)?;
        }
        catalog::visit(base, |name, _, data| {
            let name = String::from_utf16(name.split(|n| *n == 0).next()?).ok()?;
            if !name.to_ascii_lowercase().ends_with(".traypods") || name.contains([':', '\\', '/'])
            {
                return None;
            }
            next.save(&name, data)
        })
        .ok_or(Error::Models)?;
        library::visit_cache(format!("{base}\\{CACHE}"), |name, data| {
            next.cache(name, data)
        })
        .ok_or(Error::Models)?;
        next.copy_exe(exe)
    }

    fn copy_exe(mut self, exe: &str) -> Result<Self, Error> {
        // Copy the executable last. CopyFileW also preserves alternate streams.
        let source = install::regular(exe, FILE_SHARE_READ).ok_or(Error::Source)?;
        let hash =
            update::hash(&bytes(&source, MAX_FILE).ok_or(Error::Source)?).ok_or(Error::Source)?;
        let path = format!("{}\\{EXE}", self.dir);
        if unsafe { CopyFileW(wide(exe).as_ptr(), wide(&path).as_ptr(), 1) } == 0 {
            return Err(Error::Access);
        }
        self.saved.push(Saved { path, hash });
        self.locked_exe().ok_or(Error::Source)?;
        Ok(self)
    }

    pub(super) fn locked_exe(&self) -> Option<(&str, Handle)> {
        let exe = self.saved.last()?;
        Some((&exe.path, exe.verified(0)?))
    }

    pub(super) fn commit(&mut self) {
        self.committed = true;
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        // The child may already have saved changes. Do not remove modified
        // files, other people's files or folders that predate this attempt.
        for file in self.saved.iter().rev() {
            if let Some(h) = file.verified(DELETE) {
                startup::discard(&h);
            }
        }
        self.guards.clear();
        unsafe {
            if self.created_cache {
                RemoveDirectoryW(wide(&format!("{}\\{CACHE}", self.dir)).as_ptr());
            }
            if self.created_dir {
                RemoveDirectoryW(wide(&self.dir).as_ptr());
            }
        }
    }
}
