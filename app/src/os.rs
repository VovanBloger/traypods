//! Small Win32 helpers shared by the application and its local configuration.
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use core::{
    mem::size_of,
    ptr::{null, null_mut},
};
#[cfg(feature = "mini2")]
use windows_sys::Win32::System::Environment::GetEnvironmentVariableW;
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{LibraryLoader::GetModuleFileNameW, SystemInformation::*, Threading::*},
};
#[cfg(not(test))]
use windows_sys::Win32::{System::Environment::GetCommandLineW, UI::Shell::CommandLineToArgvW};

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
pub fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|x| *x == 0).unwrap_or(buf.len())])
}
pub fn put(buf: &mut [u16], v: &str) {
    if buf.is_empty() {
        return;
    }
    let n = buf.len() - 1;
    for (d, s) in buf[..n]
        .iter_mut()
        .zip(v.encode_utf16().chain(core::iter::repeat(0)))
    {
        *d = s
    }
    buf[n] = 0;
}
#[cfg(not(test))]
pub fn arguments() -> Vec<String> {
    unsafe {
        let mut n = 0;
        let argv = CommandLineToArgvW(GetCommandLineW(), &mut n);
        if argv.is_null() {
            return vec![String::from("--invalid")];
        }
        let mut result = Vec::new();
        for i in 1..n {
            let w = *argv.add(i as usize);
            let mut len = 0;
            while *w.add(len) != 0 {
                len += 1
            }
            result.push(text(core::slice::from_raw_parts(w, len)));
        }
        LocalFree(argv.cast());
        result
    }
}
pub fn clock() -> u64 {
    unsafe { GetTickCount64() }
}
#[cfg(feature = "mini2")]
pub fn now() -> String {
    unsafe {
        let mut st = SYSTEMTIME::default();
        GetSystemTime(&mut st);
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, st.wMilliseconds
        )
    }
}
#[cfg(feature = "mini2")]
pub fn env(name: &str) -> Option<String> {
    unsafe {
        let key = wide(name);
        let n = GetEnvironmentVariableW(key.as_ptr(), null_mut(), 0);
        if n == 0 || n > 32768 {
            return None;
        }
        let mut buf = vec![0; n as usize];
        let got = GetEnvironmentVariableW(key.as_ptr(), buf.as_mut_ptr(), n);
        (got > 0 && got < n).then(|| text(&buf))
    }
}
#[cfg(test)]
pub fn system_path(suffix: &str) -> Option<String> {
    unsafe {
        let mut buf = [0u16; 520];
        let n = GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) as usize;
        (n > 0 && n < buf.len()).then(|| format!("{}\\{}", text(&buf), suffix))
    }
}
pub fn executable() -> Option<String> {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let n = GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32) as usize;
        if n == 0 || n >= buf.len() {
            return None;
        }
        String::from_utf16(&buf[..n]).ok()
    }
}
pub fn app_path(suffix: &str) -> Option<String> {
    let path = executable()?;
    Some(format!("{}\\{}", path.rsplit_once('\\')?.0, suffix))
}
pub fn exists(path: &str) -> bool {
    let a = unsafe { GetFileAttributesW(wide(path).as_ptr()) };
    a != INVALID_FILE_ATTRIBUTES && a & FILE_ATTRIBUTE_DIRECTORY == 0
}
pub struct Handle(pub HANDLE);
// Only kernel handles (files, events, threads, pipes, and child processes)
// are stored here. UI and COM objects are kept on their owning thread.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Handle {
    pub fn from(raw: HANDLE) -> Option<Self> {
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            None
        } else {
            Some(Self(raw))
        }
    }
    pub fn wait(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
    }
    pub fn event() -> Option<Self> {
        Self::from(unsafe { CreateEventW(null(), 1, 0, null()) })
    }
    #[cfg(any(feature = "mini2", test))]
    pub fn auto_event() -> Option<Self> {
        Self::from(unsafe { CreateEventW(null(), 0, 0, null()) })
    }
    pub fn set(&self) {
        unsafe {
            SetEvent(self.0);
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub fn read_prefix(path: &str, limit: usize) -> Option<Vec<u8>> {
    unsafe {
        let h = Handle::from(CreateFileW(
            wide(path).as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        ))?;
        let mut b = vec![0; limit];
        let mut n = 0;
        if ReadFile(h.0, b.as_mut_ptr(), limit as u32, &mut n, null_mut()) == 0 {
            return None;
        }
        b.truncate(n as usize);
        Some(b)
    }
}
pub fn write_new(path: &str, data: &[u8]) -> bool {
    unsafe {
        let Some(h) = Handle::from(CreateFileW(
            wide(path).as_ptr(),
            GENERIC_WRITE,
            0,
            null(),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )) else {
            return false;
        };
        let mut n = 0;
        WriteFile(h.0, data.as_ptr(), data.len() as u32, &mut n, null_mut()) != 0
            && n as usize == data.len()
    }
}
pub fn atomic_report(filename: &str, body: &str) -> bool {
    let Some(dst) = app_path(filename) else {
        return false;
    };
    let tmp = format!(
        "{}.{}-{}.tmp",
        dst,
        unsafe { GetCurrentProcessId() },
        clock()
    );
    if !write_new(&tmp, body.as_bytes()) {
        return false;
    }
    let src = wide(&tmp);
    let dest = wide(&dst);
    unsafe {
        for d in [0, 8, 16, 32] {
            if d != 0 {
                Sleep(d)
            }
            if MoveFileExW(src.as_ptr(), dest.as_ptr(), MOVEFILE_REPLACE_EXISTING) != 0 {
                return true;
            }
            if !matches!(
                GetLastError(),
                ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION | ERROR_ACCESS_DENIED
            ) {
                break;
            }
        }
        DeleteFileW(src.as_ptr());
    }
    false
}

#[derive(Clone)]
pub struct Stop {
    flag: Arc<Handle>,
    pub until: u64,
}
impl Stop {
    pub fn new(ms: u64) -> Option<Self> {
        Some(Self {
            flag: Arc::new(Handle::event()?),
            until: clock().saturating_add(ms),
        })
    }
    pub fn shorter(&self, ms: u64) -> Self {
        Self {
            flag: self.flag.clone(),
            until: self.until.min(clock().saturating_add(ms)),
        }
    }
    pub fn cancel(&self) {
        self.flag.set()
    }
    pub fn stopped(&self) -> bool {
        clock() >= self.until || self.flag.wait(0)
    }
    pub fn sleep(&self, ms: u32) -> bool {
        let n = self.until.saturating_sub(clock()).min(ms as u64) as u32;
        !self.flag.wait(n) && clock() < self.until
    }
    pub fn sleep_or_event(&self, event: &Handle, ms: u32) {
        let handles = [self.flag.0, event.0];
        let timeout = self.left(ms);
        let result = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, timeout) };
        if result == WAIT_FAILED {
            self.sleep(timeout.min(1000));
        }
    }
    pub fn left(&self, max: u32) -> u32 {
        self.until.saturating_sub(clock()).min(max as u64) as u32
    }
}

// The worker is the only writer. Arc::try_unwrap transfers ownership only
// after the worker releases the result. Dropping a pending job stays safe.
struct Slot<T>(core::cell::UnsafeCell<Option<T>>);
unsafe impl<T: Send> Sync for Slot<T> {}
pub struct Task<T> {
    thread: Handle,
    slot: Arc<Slot<T>>,
}
impl<T: Send + 'static> Task<T> {
    pub fn spawn<F: FnOnce() -> T + Send + 'static>(job: F) -> Option<Self> {
        unsafe extern "system" fn entry<F: FnOnce() -> T, T>(p: *mut core::ffi::c_void) -> u32 {
            let (f, out) = *Box::from_raw(p.cast::<(F, Arc<Slot<T>>)>());
            *out.0.get() = Some(f());
            0
        }
        let slot = Arc::new(Slot::<T>(core::cell::UnsafeCell::new(None)));
        let p = Box::into_raw(Box::new((job, slot.clone())));
        let h = unsafe { CreateThread(null(), 0, Some(entry::<F, T>), p.cast(), 0, null_mut()) };
        if let Some(thread) = Handle::from(h) {
            Some(Self { thread, slot })
        } else {
            unsafe { drop(Box::from_raw(p)) }
            None
        }
    }
    pub fn done(&self) -> bool {
        self.thread.wait(0)
    }
    pub fn join(self, ms: u32) -> Option<T> {
        if !self.thread.wait(ms) {
            return None;
        }
        Arc::try_unwrap(self.slot).ok()?.0.into_inner()
    }
}
pub fn bytes<T>() -> u32 {
    size_of::<T>() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker() {
        assert_eq!(Task::spawn(|| 22).unwrap().join(1000), Some(22))
    }
    #[test]
    fn cancel() {
        let s = Stop::new(1000).unwrap();
        let t = s.shorter(500);
        s.cancel();
        assert!(t.stopped());
        assert!(!t.sleep(300))
    }
    #[test]
    fn string_limits() {
        let mut b = [1; 4];
        put(&mut b, "привет");
        assert_eq!(text(&b), "при");
        put(&mut b, "ё");
        assert_eq!(text(&b), "ё")
    }
}
