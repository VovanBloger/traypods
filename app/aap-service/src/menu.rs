//! Pipe instances are created by the supervisor (the PID pinned by TrayPods).
//! The hot path owns only inherited handles. No privileged command is accepted.
use crate::{
    os::{self, ok, Handle, Local},
    Result,
};
use alloc::boxed::Box;
use core::ptr::null_mut;
use traypods_aap::{
    order::{Pair, MAX_MESSAGE},
    proxy::UsbHciTransport,
    session::{MenuId, Session},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, SECURITY_ATTRIBUTES},
    Storage::FileSystem::*,
    System::{Pipes::*, IO::*},
};

pub const SLOTS: usize = 2;
pub fn create(name: &str, sid: &str, first: bool) -> Result<Handle> {
    if !os::valid_sid(sid) {
        return Err("pipe SID");
    }
    // Grant the specific read/write and attribute rights used by the client.
    // FILE_GENERIC_WRITE would also grant FILE_CREATE_PIPE_INSTANCE.
    // The unprivileged fixture runs the server and client under the same
    // test identity. Real instances are created only by LocalSystem.
    #[cfg(feature = "bench")]
    let owner = os::actor(os::pid())?;
    #[cfg(feature = "windows-service")]
    let owner = "SY";
    let acl = os::wide(&format!("D:P(A;;GA;;;{owner})(A;;0x00100183;;;{sid})"));
    let mut sec = null_mut();
    ok(
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                acl.as_ptr(),
                SDDL_REVISION_1,
                &mut sec,
                null_mut(),
            )
        },
        "pipe permissions",
    )?;
    let sd = Local(sec);
    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0,
        bInheritHandle: 0,
    };
    let flags = PIPE_ACCESS_DUPLEX
        | FILE_FLAG_OVERLAPPED
        | if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
    Handle::take(unsafe {
        CreateNamedPipeW(
            os::wide(name).as_ptr(),
            flags,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
            SLOTS as u32,
            512,
            512,
            100,
            &sa,
        )
    })
    .map_err(|_| {
        #[cfg(feature = "bench")]
        os::print(&format!("menu first={first} error={}\n", unsafe {
            GetLastError()
        }));
        if first {
            "create first private menu"
        } else {
            "create second private menu"
        }
    })
}
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Connect,
    Read,
    Write,
}
pub struct Pipe {
    handle: Handle,
    pub event: Handle,
    op: Box<OVERLAPPED>,
    frame: Box<[u8; MAX_MESSAGE]>,
    pending: bool,
    step: Step,
    done: u32,
    expected: usize,
    client: Option<(u32, u32)>,
    menu: Option<MenuId>,
    deadline: u64,
    closing: bool,
}
impl Pipe {
    pub fn new(handle: Handle) -> Result<Self> {
        let event = Handle::event(true)?;
        let mut p = Self {
            handle,
            event,
            op: Box::default(),
            frame: Box::new([0; MAX_MESSAGE]),
            pending: false,
            step: Step::Connect,
            done: 0,
            expected: 0,
            client: None,
            menu: None,
            deadline: u64::MAX,
            closing: false,
        };
        p.issue(Step::Connect, 0)?;
        Ok(p)
    }
    pub fn deadline(&self) -> u64 {
        self.deadline
    }
    fn issue(&mut self, step: Step, n: usize) -> Result<()> {
        self.event.reset()?;
        if n > self.frame.len() {
            return Err("message length");
        }
        self.expected = n;
        self.step = step;
        self.done = 0;
        *self.op = OVERLAPPED {
            hEvent: self.event.0,
            ..Default::default()
        };
        let h = self.handle.0;
        let mut immediate = 0u32;
        let yes = unsafe {
            match step {
                Step::Connect => ConnectNamedPipe(h, &mut *self.op),
                Step::Read => ReadFile(
                    h,
                    self.frame.as_mut_ptr(),
                    MAX_MESSAGE as u32,
                    &mut immediate,
                    &mut *self.op,
                ),
                Step::Write => WriteFile(
                    h,
                    self.frame.as_ptr(),
                    n as u32,
                    &mut immediate,
                    &mut *self.op,
                ),
            }
        };
        if yes == 0 {
            let e = unsafe { GetLastError() };
            if e == ERROR_IO_PENDING {
                self.pending = true;
                return Ok(());
            }
            if step != Step::Connect || e != ERROR_PIPE_CONNECTED {
                return Err("menu pipe closed");
            }
        }
        self.done = immediate;
        self.event.signal()
    }
    fn complete(&mut self) -> Result<usize> {
        if self.pending {
            ok(
                unsafe { GetOverlappedResult(self.handle.0, &*self.op, &mut self.done, 0) },
                "menu completion",
            )?;
            self.pending = false;
        }
        if self.step == Step::Write && self.done as usize != self.expected {
            return Err("short pipe write");
        }
        Ok(self.done as usize)
    }
    fn cancel(&mut self) {
        if self.pending {
            let mut n = 0;
            unsafe {
                CancelIoEx(self.handle.0, &*self.op);
                GetOverlappedResult(self.handle.0, &*self.op, &mut n, 1);
            }
            self.pending = false;
        }
    }
    fn authorized(&self, sid: &str) -> Result<(u32, u32)> {
        let mut id = 0;
        let mut session = 0;
        ok(
            unsafe { GetNamedPipeClientProcessId(self.handle.0, &mut id) },
            "unknown client",
        )?;
        ok(
            unsafe { GetNamedPipeClientSessionId(self.handle.0, &mut session) },
            "unknown session",
        )?;
        if id == 0
            || session != os::active_session()?
            || os::user_session(id)? != session
            || os::actor(id)? != sid
        {
            return Err("wrong menu owner");
        }
        Ok((id, session))
    }
    fn advance<T: UsbHciTransport>(
        &mut self,
        s: &mut Session<T>,
        sid: &str,
        pairs: &[Pair],
        now: u64,
    ) -> Result<()> {
        let n = self.complete()?;
        match self.step {
            Step::Connect => {
                self.client = Some(self.authorized(sid)?);
                self.deadline = now + 2000;
                self.issue(Step::Read, 0)
            }
            Step::Read => {
                if n == 0 || n > MAX_MESSAGE || Some(self.authorized(sid)?) != self.client {
                    return Err("invalid client frame");
                }
                let bytes = &self.frame[..n];
                let reply = match self.menu {
                    Some(id) => s.menu_message(id, now, bytes).map_err(|_| "no menu")?,
                    None => {
                        let (id, r) = s
                            .open_menu(pairs, now, bytes)
                            .map_err(|_| "menu rejected")?;
                        self.menu = Some(id);
                        r
                    }
                };
                if reply.is_empty() || reply.len() > MAX_MESSAGE {
                    return Err("bad reply");
                }
                self.frame[..reply.len()].copy_from_slice(&reply);
                self.deadline = now + 800;
                self.issue(Step::Write, reply.len())
            }
            Step::Write => {
                if n == 0 || n > MAX_MESSAGE {
                    return Err("menu write");
                }
                self.deadline = now + 4000;
                self.issue(Step::Read, 0)
            }
        }
    }
    pub fn service<T: UsbHciTransport>(
        &mut self,
        s: &mut Session<T>,
        sid: &str,
        pairs: &[Pair],
    ) -> Result<()> {
        let now = os::tick();
        if self.closing {
            if now < self.deadline {
                return Ok(());
            }
            self.closing = false;
            self.deadline = u64::MAX;
            if self.issue(Step::Connect, 0).is_ok() {
                return Ok(());
            }
        } else if now < self.deadline
            && (!self.event.signaled()? || self.advance(s, sid, pairs, now).is_ok())
        {
            return Ok(());
        }
        self.cancel();
        if let Some(id) = self.menu.take() {
            s.close_menu(id)
        }
        self.client = None;
        unsafe { DisconnectNamedPipe(self.handle.0) };
        self.event.reset()?;
        // Never reconnect in a tight loop on a broken pipe.
        self.closing = true;
        self.deadline = now + 15;
        Ok(())
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        self.cancel();
        unsafe { DisconnectNamedPipe(self.handle.0) };
    }
}
