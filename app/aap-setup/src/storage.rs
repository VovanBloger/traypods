//! Only fixed child names. No directory traversal or recursive deletion.
//! Reparse points and shared (hard-linked) service files are never adopted.
use super::{
    root,
    security::{self, Security},
    wide, Handle,
};
use crate::{
    digest::sha,
    engine::{Fault, Res},
    pack::{Package, HOST, PARTS},
    receipt::{Receipt, LEN},
    trust,
};
use alloc::{string::String, vec::Vec};
use core::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};

const LOG: &str = "Transaction.bin";
const DRAFT: &str = "Transaction.new";
const PART: &str = "Payload.new";

fn open(path: &str, private: bool, dir: bool) -> Res<Option<Handle>> {
    let mut flags = FILE_FLAG_OPEN_REPARSE_POINT;
    if dir {
        flags |= FILE_FLAG_BACKUP_SEMANTICS;
    }
    let raw = unsafe {
        CreateFileW(
            wide(path).as_ptr(),
            if dir {
                // Reserve deletion on the exact directory before touching its log.
                FILE_READ_ATTRIBUTES | READ_CONTROL | DELETE
            } else {
                FILE_GENERIC_READ
            },
            FILE_SHARE_READ | if dir { FILE_SHARE_WRITE } else { 0 },
            null(),
            OPEN_EXISTING,
            flags,
            null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return match unsafe { GetLastError() } {
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
            _ => Err(Fault::Files),
        };
    }
    let h = Handle::new(raw)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(h.0, &mut info) } == 0
        || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != dir
        || (private && !dir && info.nNumberOfLinks != 1)
    {
        return Err(Fault::Files);
    }
    if private {
        security::private_file(h.0)?;
    }
    Ok(Some(h))
}
pub fn read(path: &str, max: usize, private: bool) -> Res<Option<Vec<u8>>> {
    let Some(h) = open(path, private, false)? else {
        return Ok(None);
    };
    let mut size = 0;
    if unsafe { GetFileSizeEx(h.0, &mut size) } == 0 || size < 0 || size as u64 > max as u64 {
        return Err(Fault::Files);
    }
    let mut buf = vec![0; size as usize];
    let mut done = 0;
    if unsafe { ReadFile(h.0, buf.as_mut_ptr(), size as u32, &mut done, null_mut()) } == 0
        || done as i64 != size
    {
        return Err(Fault::Files);
    }
    Ok(Some(buf))
}
pub fn matches(path: &str, i: usize, private: bool) -> Res<bool> {
    let part = &PARTS[i];
    let Some(data) = read(path, part.end - part.start, private)? else {
        return Ok(false);
    };
    if sha(&data) != Some(part.hash) {
        return Err(Fault::Conflict);
    }
    Ok(true)
}
fn put(path: &str, data: &[u8]) -> Res<()> {
    let security = Security::new()?;
    let h = Handle::new(unsafe {
        CreateFileW(
            wide(path).as_ptr(),
            GENERIC_WRITE | READ_CONTROL,
            0,
            security.attrs(),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL | FILE_FLAG_WRITE_THROUGH,
            null_mut(),
        )
    })?;
    security::private_file(h.0)?;
    let mut count = 0;
    if unsafe {
        WriteFile(
            h.0,
            data.as_ptr(),
            data.len() as u32,
            &mut count,
            null_mut(),
        )
    } == 0
        || count as usize != data.len()
        || unsafe { FlushFileBuffers(h.0) } == 0
    {
        return Err(Fault::Files);
    }
    Ok(())
}
fn delete(path: &str) -> Res<()> {
    if unsafe { DeleteFileW(wide(path).as_ptr()) } == 0 {
        return Err(Fault::Files);
    }
    Ok(())
}
fn discard_stage(path: &str) -> Res<()> {
    // Only temporary names under the installer-owned, locked directory.
    if open(path, true, false)?.is_some() {
        delete(path)?
    }
    Ok(())
}
fn publish(from: &str, to: &str, replace: bool) -> Res<()> {
    let flags = MOVEFILE_WRITE_THROUGH
        | if replace {
            MOVEFILE_REPLACE_EXISTING
        } else {
            0
        };
    if unsafe { MoveFileExW(wide(from).as_ptr(), wide(to).as_ptr(), flags) } == 0 {
        return Err(Fault::Files);
    }
    Ok(())
}

pub struct Home {
    pub path: String,
    anchor: Option<Handle>,
}
impl Home {
    pub fn open() -> Res<Self> {
        let path = root()?;
        let anchor = open(&path, true, true)?;
        Ok(Self { path, anchor })
    }
    pub fn file(&self, n: usize) -> String {
        self.child(PARTS[n].name)
    }
    fn child(&self, name: &str) -> String {
        format!("{}\\{}", self.path, name)
    }
    fn only_log(&self) -> Res<()> {
        let mut item = WIN32_FIND_DATAW::default();
        let raw = unsafe { FindFirstFileW(wide(&self.child("*")).as_ptr(), &mut item) };
        if raw == INVALID_HANDLE_VALUE {
            return Err(Fault::Journal);
        }
        let outcome = loop {
            if !super::text(&item.cFileName).is_ok_and(|s| matches!(s.as_str(), "." | ".." | LOG)) {
                break Err(Fault::Conflict);
            }
            if unsafe { FindNextFileW(raw, &mut item) } == 0 {
                break if unsafe { GetLastError() } == ERROR_NO_MORE_FILES {
                    Ok(())
                } else {
                    Err(Fault::Files)
                };
            }
        };
        unsafe {
            FindClose(raw);
        }
        outcome
    }
    pub fn receipt(&self) -> Res<Option<Receipt>> {
        if self.anchor.is_none() {
            return Ok(None);
        }
        let data = read(&self.child(LOG), LEN, true)?.ok_or(Fault::Journal)?;
        Ok(Some(Receipt::decode(&data).ok_or(Fault::Journal)?))
    }
    pub fn write(&mut self, old: Option<Receipt>, new: Option<Receipt>) -> Res<()> {
        if self.receipt()? != old {
            return Err(Fault::Journal);
        }
        let pending = self.child(DRAFT);
        let main = self.child(LOG);
        if let Some(next) = new {
            let raw = next.encode().ok_or(Fault::Journal)?;
            let started = self.anchor.is_none();
            if started {
                let sd = Security::new()?;
                if unsafe { CreateDirectoryW(wide(&self.path).as_ptr(), sd.attrs()) } == 0 {
                    return Err(Fault::Conflict);
                }
                self.anchor = Some(open(&self.path, true, true)?.ok_or(Fault::Files)?);
            } else {
                discard_stage(&pending)?;
            }
            if let Err(e) = put(&pending, &raw).and_then(|_| publish(&pending, &main, !started)) {
                if started {
                    let _ = discard_stage(&pending);
                    self.anchor = None;
                    unsafe {
                        RemoveDirectoryW(wide(&self.path).as_ptr());
                    }
                }
                return Err(e);
            }
        } else {
            if old.is_none_or(|r| r.count != 0) {
                return Err(Fault::Journal);
            }
            discard_stage(&pending)?;
            self.only_log()?;
            let anchor = self.anchor.as_ref().ok_or(Fault::Journal)?;
            let info = FILE_DISPOSITION_INFO { DeleteFile: true };
            let raw = old.and_then(|r| r.encode()).ok_or(Fault::Journal)?;
            delete(&main)?;
            // Mark only this exact empty directory, keeping its name locked.
            // If another file appeared, keep it and restore the retry record.
            if unsafe {
                SetFileInformationByHandle(
                    anchor.0,
                    FileDispositionInfo,
                    core::ptr::addr_of!(info).cast(),
                    size_of_val(&info) as u32,
                )
            } == 0
            {
                put(&pending, &raw)
                    .and_then(|_| publish(&pending, &main, false))
                    .map_err(|_| Fault::Journal)?;
                return Err(Fault::Files);
            }
            self.anchor = None;
        }
        Ok(())
    }
    pub fn extract(&self, p: &Package) -> Res<()> {
        let stage = self.child(PART);
        for i in 0..PARTS.len() {
            put(&stage, p.at(i))?;
            let to = self.file(i);
            publish(&stage, &to, false)?;
            if !matches(&to, i, true)? {
                return Err(Fault::Files);
            }
        }
        for base in [0, 3] {
            trust::set(&self.path, base).map_err(|_| Fault::Trust)?;
        }
        Ok(())
    }
    pub fn clean(&self, include_host: bool) -> Res<()> {
        discard_stage(&self.child(PART))?;
        for i in 0..HOST + usize::from(include_host) {
            let name = self.file(i);
            if matches(&name, i, true)? {
                delete(&name)?
            }
        }
        Ok(())
    }
    pub fn host(&self) -> Res<String> {
        let exe = self.file(HOST);
        if !matches(&exe, HOST, true)? {
            return Err(Fault::Conflict);
        }
        Ok(exe)
    }
}
