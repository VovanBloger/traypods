//! Bounded cold start of the stock ADB server, plus an isolated test transport.
//! No command shell or user-controlled executable names. Only this child's
//! three handles are inherited, even when discovery and radio startup overlap.
use crate::os::{bytes, wide, Handle, Stop};
use alloc::{string::String, vec::Vec};
use core::{
    mem::size_of_val,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Pipes::*, Threading::*},
    },
};

fn quote(out: &mut String, s: &str) {
    out.push('"');
    let mut slashes = 0;
    for c in s.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        let n = if c == '"' { slashes * 2 + 1 } else { slashes };
        for _ in 0..n {
            out.push('\\')
        }
        slashes = 0;
        out.push(c)
    }
    for _ in 0..slashes * 2 {
        out.push('\\')
    }
    out.push('"')
}
fn pipe() -> Option<(Handle, Handle)> {
    let mut rd = null_mut();
    let mut wr = null_mut();
    if unsafe { CreatePipe(&mut rd, &mut wr, null(), 8192) } == 0 {
        return None;
    }
    Some((Handle::from(rd)?, Handle::from(wr)?))
}
pub struct Child {
    process: Handle,
    rx: Handle,
    tx: Option<Handle>,
    pending: Vec<u8>,
}
impl Drop for Child {
    fn drop(&mut self) {
        self.tx.take();
        if !self.process.wait(0) {
            unsafe {
                TerminateProcess(self.process.0, 1);
            }
            self.process.wait(150);
        }
    }
}
impl Child {
    pub fn open(exe: &str, args: &[&str], stream: bool) -> Option<Self> {
        if !exe.as_bytes().get(1..3).is_some_and(|v| v == b":\\") || exe.contains('\0') {
            return None;
        }
        let mut line = String::new();
        quote(&mut line, exe);
        for arg in args {
            if arg.contains('\0') {
                return None;
            }
            line.push(' ');
            quote(&mut line, arg);
        }
        let mut cmd = wide(&line);
        if cmd.len() > 32767 {
            return None;
        }
        let (rd, tx) = pipe()?;
        let (rx, wr) = pipe()?;
        unsafe {
            let err = Handle::from(CreateFileW(
                w!("NUL"),
                GENERIC_WRITE,
                FILE_SHARE_WRITE | FILE_SHARE_READ,
                null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            ))?;
            let handles = [rd.0, wr.0, err.0];
            for h in handles {
                if SetHandleInformation(h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) == 0 {
                    return None;
                }
            }
            let mut n = 0;
            InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut n);
            if n == 0 || n > 65536 {
                return None;
            }
            let mut storage = vec![0usize; n.div_ceil(core::mem::size_of::<usize>())];
            let attrs = storage.as_mut_ptr().cast();
            if InitializeProcThreadAttributeList(attrs, 1, 0, &mut n) == 0 {
                return None;
            }
            let mut pi = PROCESS_INFORMATION::default();
            let mut si = STARTUPINFOEXW::default();
            si.StartupInfo.cb = bytes::<STARTUPINFOEXW>();
            si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            si.StartupInfo.hStdInput = rd.0;
            si.StartupInfo.hStdOutput = wr.0;
            si.StartupInfo.hStdError = err.0;
            si.lpAttributeList = attrs;
            let ok = UpdateProcThreadAttribute(
                attrs,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_ptr().cast(),
                size_of_val(&handles),
                null_mut(),
                null(),
            ) != 0
                && CreateProcessW(
                    wide(exe).as_ptr(),
                    cmd.as_mut_ptr(),
                    null(),
                    null(),
                    1,
                    CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT,
                    null(),
                    null(),
                    &si.StartupInfo,
                    &mut pi,
                ) != 0;
            DeleteProcThreadAttributeList(attrs);
            if !ok {
                return None;
            }
            CloseHandle(pi.hThread);
            Some(Self {
                process: Handle::from(pi.hProcess)?,
                rx,
                tx: stream.then_some(tx),
                pending: Vec::new(),
            })
        }
    }
    fn drain(&mut self) -> bool {
        unsafe {
            let mut available = 0u32;
            if PeekNamedPipe(
                self.rx.0,
                null_mut(),
                0,
                null_mut(),
                &mut available,
                null_mut(),
            ) == 0
            {
                return GetLastError() == ERROR_BROKEN_PIPE;
            }
            if available == 0 {
                return true;
            }
            if available > 65536 || self.pending.len() + available as usize > 65536 {
                return false;
            }
            let old = self.pending.len();
            self.pending.resize(old + available as usize, 0);
            let mut n = 0;
            if ReadFile(
                self.rx.0,
                self.pending[old..].as_mut_ptr(),
                available,
                &mut n,
                null_mut(),
            ) == 0
            {
                return false;
            }
            self.pending.truncate(old + n as usize);
            true
        }
    }
    pub fn done(&self) -> bool {
        self.process.wait(0)
    }

    // Non-blocking for helpers whose one short response fits inside the pipe.
    pub fn response(mut self) -> Option<Vec<u8>> {
        let mut exit = 1;
        if !self.done()
            || !self.drain()
            || unsafe { GetExitCodeProcess(self.process.0, &mut exit) } == 0
            || exit != 0
        {
            return None;
        }
        Some(core::mem::take(&mut self.pending))
    }

    pub fn request(exe: &str, args: &[&str], stop: &Stop) -> Option<Vec<u8>> {
        if stop.stopped() {
            return None;
        }
        let mut p = Self::open(exe, args, false)?;
        while !stop.stopped() {
            if !p.drain() {
                return None;
            }
            if p.process.wait(stop.left(16)) {
                return p.response();
            }
        }
        None
    }
    #[cfg(test)]
    pub fn keep(&self) -> bool {
        let Some(to) = &self.tx else { return false };
        let mut n = 0;
        // One five-byte request at a time, always acknowledged before another.
        unsafe { WriteFile(to.0, b"KEEP\n".as_ptr(), 5, &mut n, null_mut()) != 0 && n == 5 }
    }
    #[cfg(test)]
    pub fn expect(&mut self, word: &[u8], stop: &Stop) -> bool {
        let mut blanks = 0;
        while !stop.stopped() {
            if !self.drain() {
                return false;
            }
            while let Some(pos) = self.pending.iter().position(|c| *c == b'\n') {
                let line = self.pending[..pos].trim_ascii();
                if line == word {
                    self.pending.drain(..=pos);
                    return true;
                }
                if !line.is_empty() || blanks >= 3 {
                    return false;
                }
                blanks += 1;
                self.pending.drain(..=pos);
            }
            if self.process.wait(stop.left(20)) {
                if !self.drain() {
                    return false;
                }
                return self.pending.trim_ascii() == word;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::os::system_path;
    use windows_sys::{Win32::Foundation::LocalFree, Win32::UI::Shell::CommandLineToArgvW};
    #[test]
    fn windows_roundtrip() {
        let args = [
            "sample.exe",
            r#"C:\sample path\"#,
            "",
            r#"a\b"c\\\""#,
            "a\nbc \"$v\" Привет",
        ];
        let mut raw = String::new();
        for arg in args {
            if !raw.is_empty() {
                raw.push(' ')
            }
            quote(&mut raw, arg)
        }
        let mut count = 0;
        unsafe {
            let result = CommandLineToArgvW(wide(&raw).as_ptr(), &mut count);
            assert!(!result.is_null());
            assert_eq!(count as usize, args.len());
            for (i, s) in args.iter().enumerate() {
                let v = wide(s);
                assert_eq!(core::slice::from_raw_parts(*result.add(i), v.len()), &v)
            }
            LocalFree(result.cast());
        }
    }
    #[test]
    fn roundtrip_pipes() {
        let exe = system_path(r"WindowsPowerShell\v1.0\powershell.exe").unwrap();
        let stop = Stop::new(9000).unwrap();
        let mut c=Child::open(&exe,&["-NoProfile","-NonInteractive","-Command",
       r#"[Console]::WriteLine("OPEN");if([Console]::ReadLine() -eq 'KEEP'){[Console]::WriteLine("HELD")}"#],true).unwrap();
        assert!(c.expect(b"OPEN", &stop));
        assert!(c.keep());
        assert!(c.expect(b"HELD", &stop));
        let bytes = Child::request(
            &exe,
            &["-NoProfile", "-NonInteractive", "-Command", "'okay'"],
            &stop,
        )
        .unwrap();
        assert_eq!(bytes.trim_ascii(), b"okay");
        stop.cancel();
        assert!(Child::request(&exe, &["-NoProfile", "-Command", "'ignored'"], &stop).is_none());
    }
}
