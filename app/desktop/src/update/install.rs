//! The old process stays alive until the new tray acknowledges startup.
//! All paths are derived locally from this image. No installer is registered,
//! no settings file is read or written here, and no file is fetched at startup.
use super::manifest::{Release, CURRENT};
use crate::os::{self, wide, Handle};
use alloc::string::String;
use core::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Security::Cryptography::*,
    Storage::FileSystem::*,
    System::{
        Threading::*,
        WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
    },
};

fn event_name(ticket: u64) -> alloc::vec::Vec<u16> {
    wide(&format!("Local\\TrayPods.Updated.{ticket}"))
}

// Only a process running the exact requested version can confirm the handoff.
pub(crate) fn acknowledge(ticket: u64) -> bool {
    let Some(event) =
        Handle::from(unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, event_name(ticket).as_ptr()) })
    else {
        return false;
    };
    unsafe { SetEvent(event.0) != 0 }
}
fn ticket() -> Option<u64> {
    let mut buf = [0u8; 8];
    let status = unsafe {
        BCryptGenRandom(
            null_mut(),
            buf.as_mut_ptr(),
            8,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    let n = u64::from_le_bytes(buf);
    (status >= 0 && n != 0).then_some(n)
}

pub(crate) fn launch(exe: &str, args: &str) -> Option<Handle> {
    let cwd = wide(&exe[..=exe.rfind('\\')?]);
    let mut line = wide(&format!("\"{exe}\" {args}"));
    let mut pi = PROCESS_INFORMATION::default();
    let si = STARTUPINFOW {
        cb: os::bytes::<STARTUPINFOW>(),
        ..Default::default()
    };
    unsafe {
        if CreateProcessW(
            wide(exe).as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_NO_WINDOW,
            null(),
            cwd.as_ptr(),
            &si,
            &mut pi,
        ) == 0
        {
            return None;
        }
        CloseHandle(pi.hThread);
        Handle::from(pi.hProcess)
    }
}

pub(crate) fn regular(path: &str, share: u32) -> Option<Handle> {
    open_file(path, share, GENERIC_READ)
}
pub(crate) fn open_file(path: &str, share: u32, access: u32) -> Option<Handle> {
    unsafe {
        let h = Handle::from(CreateFileW(
            wide(path).as_ptr(),
            access,
            share,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        ))?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        if GetFileInformationByHandle(h.0, &mut info) == 0
            || info.nNumberOfLinks != 1
            || info.dwFileAttributes
                & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_OFFLINE)
                != 0
        {
            return None;
        }
        Some(h)
    }
}

pub(crate) fn destination() -> Option<String> {
    let exe = os::executable()?;
    let b = exe.as_bytes();
    if !b.first()?.is_ascii_alphabetic()
        || b.get(1..3)? != b":\\"
        || b[3..].contains(&b':')
        || !b
            .get(b.len().checked_sub(4)?..)?
            .eq_ignore_ascii_case(b".exe")
    {
        return None;
    }
    if !matches!(
        unsafe { GetDriveTypeW(wide(&exe[..3]).as_ptr()) },
        DRIVE_FIXED | DRIVE_REMOVABLE
    ) {
        return None;
    }
    regular(&exe, FILE_SHARE_READ | FILE_SHARE_DELETE)?;
    Some(exe)
}

pub(crate) struct Temporary(String);
impl Temporary {
    pub(crate) fn keep(mut self) -> String {
        core::mem::take(&mut self.0)
    }
    pub(crate) fn save(path: String, bytes: &[u8]) -> Option<Self> {
        unsafe {
            let file = Handle::from(CreateFileW(
                wide(&path).as_ptr(),
                GENERIC_WRITE,
                0,
                null(),
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            ))?;
            let temp = Self(path);
            let mut n = 0;
            let ok = WriteFile(
                file.0,
                bytes.as_ptr(),
                bytes.len() as u32,
                &mut n,
                null_mut(),
            ) != 0
                && n as usize == bytes.len()
                && FlushFileBuffers(file.0) != 0;
            drop(file);
            ok.then_some(temp)
        }
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        if !self.0.is_empty() {
            unsafe {
                DeleteFileW(wide(&self.0).as_ptr());
            }
        }
    }
}

// Both a signed update and a change of location must bring up a real tray
// before the old process can hand over. The ticket never contains a path.
pub(crate) struct Signal {
    pub(crate) ticket: u64,
    ready: Handle,
}
impl Signal {
    pub(crate) fn new() -> Option<Self> {
        let ticket = ticket()?;
        let ready =
            Handle::from(unsafe { CreateEventW(null(), 1, 0, event_name(ticket).as_ptr()) })?;
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(Self { ticket, ready })
    }

    pub(crate) fn confirmed(&self, child: &Handle, commit: impl FnOnce() -> bool) -> bool {
        let events = [child.0, self.ready.0];
        if unsafe { WaitForMultipleObjects(2, events.as_ptr(), 0, 20_000) } == WAIT_OBJECT_0 + 1
            && !child.wait(1200)
            && commit()
        {
            return true;
        }
        if !child.wait(0) {
            // This is exclusively the process just created by this handoff.
            unsafe {
                TerminateProcess(child.0, 1);
            }
            child.wait(3000);
        }
        false
    }
}

pub(crate) struct Handoff {
    exe: String,
    backup: String,
    release: Release,
    signal: Signal,
}
impl Handoff {
    pub(super) fn replace(release: Release, bytes: &[u8]) -> Option<Self> {
        if !release.newer() || !release.matches(bytes) {
            return None;
        }
        let exe = destination()?;
        let signal = Signal::new()?;
        let ticket = signal.ticket;
        let backup = format!("{exe}.v{CURRENT}.{ticket}.bak");
        let mut tmp = Temporary::save(format!("{exe}.{ticket}.tmp"), bytes)?;
        if unsafe { GetFileAttributesW(wide(&backup).as_ptr()) } != INVALID_FILE_ATTRIBUTES {
            return None;
        }
        let swapped = unsafe {
            ReplaceFileW(
                wide(&exe).as_ptr(),
                wide(&tmp.0).as_ptr(),
                wide(&backup).as_ptr(),
                0,
                null(),
                null_mut(),
            ) != 0
        };
        if !swapped {
            // ReplaceFile can fail after moving the old image to the backup.
            if os::exists(&backup) && !os::exists(&exe) {
                unsafe {
                    MoveFileExW(
                        wide(&backup).as_ptr(),
                        wide(&exe).as_ptr(),
                        MOVEFILE_WRITE_THROUGH,
                    );
                }
            }
            return None;
        }
        tmp.0.clear();
        Some(Self {
            exe,
            backup,
            release,
            signal,
        })
    }

    // Re-read the actual replacement under a lock which denies new writes and
    // renames. Hold it through CreateProcess; a failed verification never runs.
    fn start_checked(&self) -> Option<Handle> {
        let locked = regular(&self.exe, FILE_SHARE_READ)?;
        let mut buf = vec![0u8; self.release.len + 1];
        let mut n = 0;
        if unsafe {
            ReadFile(
                locked.0,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut n,
                null_mut(),
            )
        } == 0
            || !self.release.matches(&buf[..n as usize])
        {
            return None;
        }
        launch(
            &self.exe,
            &format!(
                "--updated {} {}",
                self.signal.ticket,
                self.release.version.label()
            ),
        )
    }

    fn started(&self) -> bool {
        let Some(child) = self.start_checked() else {
            return false;
        };
        self.signal.confirmed(&child, || true)
    }

    // Called after dropping the audio controller, windows and single-instance
    // lock. The previous image is left alongside a successful installation.
    pub(crate) fn finish(self) -> i32 {
        if self.started() {
            return 0;
        }
        for _ in 0..20 {
            if unsafe {
                MoveFileExW(
                    wide(&self.backup).as_ptr(),
                    wide(&self.exe).as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            } != 0
            {
                return if launch(&self.exe, "--rollback").is_some() {
                    10
                } else {
                    11
                };
            }
            unsafe {
                Sleep(100);
            }
        }
        12
    }
}
