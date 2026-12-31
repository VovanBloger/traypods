use crate::Result;
use alloc::{string::String, vec::Vec};
use core::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, Cryptography::*, *},
    Storage::FileSystem::{ReadFile, WriteFile},
    System::{
        RemoteDesktop::ProcessIdToSessionId, SystemInformation::GetTickCount64, Threading::*,
    },
};

pub fn tick() -> u64 {
    unsafe { GetTickCount64() }
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn ok(yes: i32, err: &'static str) -> Result<()> {
    if yes == 0 {
        Err(err)
    } else {
        Ok(())
    }
}
pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut v = [0; N];
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            v.as_mut_ptr(),
            N as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } < 0
    {
        return Err("system RNG");
    }
    Ok(v)
}
pub fn pid() -> u32 {
    unsafe { GetCurrentProcessId() }
}
pub fn user_session(process: u32) -> Result<u32> {
    let mut id = 0;
    ok(
        unsafe { ProcessIdToSessionId(process, &mut id) },
        "process session",
    )?;
    Ok(id)
}
pub fn active_session() -> Result<u32> {
    #[cfg(all(feature = "bench", not(feature = "windows-service")))]
    {
        user_session(pid())
    }
    #[cfg(feature = "windows-service")]
    {
        let v =
            unsafe { windows_sys::Win32::System::RemoteDesktop::WTSGetActiveConsoleSessionId() };
        if v == 0 || v == u32::MAX {
            Err("inactive console")
        } else {
            Ok(v)
        }
    }
}

pub struct Handle(pub HANDLE);
impl Handle {
    pub fn take(raw: HANDLE) -> Result<Self> {
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            Err("invalid OS handle")
        } else {
            Ok(Self(raw))
        }
    }
    pub fn event(manual: bool) -> Result<Self> {
        Self::take(unsafe { CreateEventW(null(), manual.into(), 0, null()) })
    }
    pub fn signaled(&self) -> Result<bool> {
        wait(&[self.0], 0).map(|r| r.is_some())
    }
    pub fn signal(&self) -> Result<()> {
        ok(unsafe { SetEvent(self.0) }, "signal event")
    }
    pub fn reset(&self) -> Result<()> {
        ok(unsafe { ResetEvent(self.0) }, "reset event")
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}
pub fn wait(h: &[HANDLE], ms: u32) -> Result<Option<usize>> {
    if h.is_empty() || h.len() > 64 {
        return Err("wait count");
    }
    let r = unsafe { WaitForMultipleObjects(h.len() as u32, h.as_ptr(), 0, ms) };
    if r == WAIT_TIMEOUT {
        Ok(None)
    } else if (r as usize) < h.len() {
        Ok(Some(r as usize))
    } else {
        Err("wait failure")
    }
}
pub fn write(handle: HANDLE, data: &[u8]) -> Result<()> {
    let mut done = 0;
    ok(
        unsafe {
            WriteFile(
                handle,
                data.as_ptr(),
                data.len() as u32,
                &mut done,
                null_mut(),
            )
        },
        "pipe write",
    )?;
    if done as usize != data.len() {
        return Err("short write");
    }
    Ok(())
}
pub fn read(handle: HANDLE, buf: &mut [u8]) -> Result<usize> {
    let mut done = 0;
    ok(
        unsafe {
            ReadFile(
                handle,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut done,
                null_mut(),
            )
        },
        "pipe read",
    )?;
    if done == 0 {
        Err("pipe eof")
    } else {
        Ok(done as usize)
    }
}
#[cfg(feature = "bench")]
pub fn print(s: &str) {
    use windows_sys::Win32::System::Console::*;
    let _ = write(unsafe { GetStdHandle(STD_OUTPUT_HANDLE) }, s.as_bytes());
}
pub struct Local(pub *mut core::ffi::c_void);
impl Drop for Local {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}
pub fn sid_string(sid: PSID) -> Result<String> {
    let mut ptr = null_mut();
    ok(unsafe { ConvertSidToStringSidW(sid, &mut ptr) }, "SID text")?;
    let mem = Local(ptr.cast());
    // A valid SID fits 184 UTF-16 code units including the terminator.
    let mut n = 0;
    while n < 184 && unsafe { *ptr.add(n) } != 0 {
        n += 1
    }
    if n == 184 {
        return Err("long SID");
    }
    let out = String::from_utf16(unsafe { core::slice::from_raw_parts(ptr, n) })
        .map_err(|_| "SID encoding");
    drop(mem);
    out
}
pub fn token_sid(process: HANDLE) -> Result<String> {
    let mut raw = null_mut();
    ok(
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut raw) },
        "open token",
    )?;
    let token = Handle::take(raw)?;
    let mut n = 0;
    let mut buf = [0usize; 64];
    ok(
        unsafe {
            GetTokenInformation(
                token.0,
                TokenUser,
                buf.as_mut_ptr().cast(),
                size_of_val(&buf) as u32,
                &mut n,
            )
        },
        "read token",
    )?;
    if n < size_of::<TOKEN_USER>() as u32 {
        return Err("short token");
    }
    sid_string(unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid })
}
pub fn actor(process: u32) -> Result<String> {
    let p = Handle::take(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process) })?;
    token_sid(p.0)
}
pub fn valid_sid(s: &str) -> bool {
    if s.len() > 180
        || !s.starts_with("S-1-")
        || !s[4..].bytes().all(|v| v.is_ascii_digit() || v == b'-')
    {
        return false;
    }
    let mut p = null_mut();
    if unsafe { ConvertStringSidToSidW(wide(s).as_ptr(), &mut p) } == 0 {
        return false;
    }
    let keep = Local(p);
    sid_string(keep.0).is_ok_and(|t| t == s)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ProcessRef {
    pub pid: u32,
    pub created: u64,
}
impl ProcessRef {
    pub fn read(handle: &Handle) -> Result<Self> {
        let mut times = [FILETIME::default(); 4];
        let [start, end, kernel, user] = &mut times;
        ok(
            unsafe { GetProcessTimes(handle.0, start, end, kernel, user) },
            "worker times",
        )?;
        let pid = unsafe { GetProcessId(handle.0) };
        let created = (u64::from(start.dwHighDateTime) << 32) | u64::from(start.dwLowDateTime);
        if pid <= 4 || created == 0 {
            return Err("unknown worker");
        }
        Ok(Self { pid, created })
    }
    pub fn wait_for_exit(self) -> Result<()> {
        let raw = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                self.pid,
            )
        };
        if raw.is_null() {
            return if unsafe { GetLastError() } == ERROR_INVALID_PARAMETER {
                Ok(())
            } else {
                Err("cannot prove worker exit")
            };
        }
        let handle = Handle::take(raw)?;
        if Self::read(&handle)? != self || wait(&[handle.0], 2000)?.is_some() {
            Ok(())
        } else {
            Err("old worker still active")
        }
    }
}
