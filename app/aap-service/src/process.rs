//! Private child. No shell, arbitrary executable path or inherited job handle.
//! Windows places the process in this job as part of creation. The parent's
//! last job handle is the independent fail-safe if the supervisor exits.
use crate::{
    contract::{Profile, Ticket, LIMIT},
    menu::{self, SLOTS},
    os::{self, ok, Handle},
    Result,
};
use alloc::{string::String, vec::Vec};
use core::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Console::*, JobObjects::*, LibraryLoader::*, Pipes::*, Threading::*},
};

struct Attr {
    storage: Vec<usize>,
}
impl Attr {
    fn new() -> Result<Self> {
        let mut n = 0;
        unsafe { InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut n) };
        if n == 0 || n > 65536 {
            return Err("attribute length");
        }
        let mut storage = vec![0usize; n.div_ceil(size_of::<usize>())];
        ok(
            unsafe { InitializeProcThreadAttributeList(storage.as_mut_ptr().cast(), 2, 0, &mut n) },
            "attributes",
        )?;
        Ok(Self { storage })
    }
    fn ptr(&mut self) -> *mut c_void {
        self.storage.as_mut_ptr().cast()
    }
    fn add(&mut self, kind: u32, h: &[HANDLE]) -> Result<()> {
        ok(
            unsafe {
                UpdateProcThreadAttribute(
                    self.ptr(),
                    0,
                    kind as usize,
                    h.as_ptr().cast(),
                    size_of_val(h),
                    null_mut(),
                    null(),
                )
            },
            "process attribute",
        )
    }
}
impl Drop for Attr {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.ptr()) }
    }
}
pub(crate) fn job(max: u32) -> Result<Handle> {
    let job = Handle::take(unsafe { CreateJobObjectW(null(), null()) })?;
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
    info.BasicLimitInformation.ActiveProcessLimit = max;
    ok(
        unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size_of_val(&info) as u32,
            )
        },
        "private job",
    )?;
    Ok(job)
}
pub(crate) fn pipe() -> Result<(Handle, Handle)> {
    let (mut r, mut w) = (null_mut(), null_mut());
    ok(
        unsafe { CreatePipe(&mut r, &mut w, null(), 8192) },
        "bootstrap pipe",
    )?;
    Ok((Handle::take(r)?, Handle::take(w)?))
}
pub(crate) enum Task {
    Pump,
    #[cfg(feature = "bench")]
    CrashFixture,
}
pub(crate) fn spawn(job: &Handle, list: &[HANDLE], task: Task) -> Result<Handle> {
    if list.len() < 2 {
        return Err("worker handle count");
    }
    let mut app = vec![0u16; 32768];
    let n = unsafe { GetModuleFileNameW(null_mut(), app.as_mut_ptr(), app.len() as u32) } as usize;
    if n == 0 || n >= app.len() {
        return Err("image path");
    }
    let mut cmd = os::wide(match task {
        Task::Pump => "TrayPods-Aap-Host.exe --pump",
        #[cfg(feature = "bench")]
        Task::CrashFixture => "TrayPods-Aap-Host.exe --fixture-loss",
    });
    let jobs = [job.0];
    let mut attrs = Attr::new()?;
    for h in list {
        ok(
            unsafe { SetHandleInformation(*h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) },
            "inheritance",
        )?;
    }
    let create = (|| {
        attrs.add(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, list)?;
        attrs.add(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;
        let mut info = STARTUPINFOEXW::default();
        info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        info.StartupInfo.hStdInput = list[0];
        info.StartupInfo.hStdOutput = list[1];
        info.StartupInfo.hStdError = list[1];
        info.lpAttributeList = attrs.ptr();
        let mut pi = PROCESS_INFORMATION::default();
        ok(
            unsafe {
                CreateProcessW(
                    app.as_ptr(),
                    cmd.as_mut_ptr(),
                    null(),
                    null(),
                    1,
                    CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT,
                    null(),
                    null(),
                    &info.StartupInfo,
                    &mut pi,
                )
            },
            "create pump in job",
        )?;
        let _thread = Handle::take(pi.hThread)?;
        Handle::take(pi.hProcess)
    })();
    for h in list {
        unsafe { SetHandleInformation(*h, HANDLE_FLAG_INHERIT, 0) };
    }
    create
}
const HANDLES: usize = 4 + SLOTS;
const HEADER: usize = 16 + HANDLES * 8;
fn boot(profile: &Profile, handles: &[HANDLE], case: u32) -> Result<Vec<u8>> {
    let config = profile.pack();
    if config.len() > LIMIT || handles.len() != HANDLES {
        return Err("bootstrap bound");
    }
    let mut v = b"TPW1".to_vec();
    v.extend(os::pid().to_le_bytes());
    v.extend(case.to_le_bytes());
    v.extend((config.len() as u32).to_le_bytes());
    for h in handles {
        v.extend((*h as u64).to_le_bytes());
    }
    v.extend(config.as_bytes());
    Ok(v)
}

pub struct Worker {
    pub process: Handle,
    job: Option<Handle>,
    begin: Handle,
    status: Handle,
    stop: Handle,
    ready: Handle,
    pub online: Handle,
    pub beat: Handle,
}
impl Worker {
    pub fn launch(profile: &Profile, path: &str, case: u32) -> Result<Self> {
        let (job, stop, ready, online, beat) = (
            job(1)?,
            Handle::event(true)?,
            Handle::event(true)?,
            Handle::event(true)?,
            Handle::event(false)?,
        );
        let (boot_in, begin) = pipe()?;
        let (status, boot_out) = pipe()?;
        let menus = (0..SLOTS)
            .map(|i| menu::create(path, &profile.sid, i == 0))
            .collect::<Result<Vec<_>>>()?;
        let mut list = vec![boot_in.0, boot_out.0, stop.0, ready.0, online.0, beat.0];
        list.extend(menus.iter().map(|h| h.0));
        let initial = boot(profile, &list[2..], case)?;
        let process = spawn(&job, &list, Task::Pump)?;
        drop((boot_in, boot_out, menus));
        let w = Self {
            process,
            job: Some(job),
            begin,
            status,
            stop,
            ready,
            online,
            beat,
        };
        os::write(w.begin.0, &initial)?;
        Ok(w)
    }
    pub fn ticket(&self) -> Result<Ticket> {
        let start = os::tick();
        loop {
            let mut avail = 0;
            ok(
                unsafe {
                    PeekNamedPipe(
                        self.status.0,
                        null_mut(),
                        0,
                        null_mut(),
                        &mut avail,
                        null_mut(),
                    )
                },
                "child status",
            )?;
            if avail >= 6 {
                let mut ack = [0; 6];
                if os::read(self.status.0, &mut ack)? != 6 || ack[..4] != *b"TPP1" {
                    return Err("child declined setup");
                }
                return Ticket::new(u16::from_le_bytes([ack[4], ack[5]]));
            }
            if os::tick() - start >= 6000 || os::wait(&[self.process.0], 20)?.is_some() {
                return Err("worker unavailable");
            }
        }
    }
    pub fn activate(&self, r: &Ticket) -> Result<()> {
        os::write(self.begin.0, r.bus.as_bytes())?;
        if os::wait(&[self.process.0, self.ready.0], 5500)? != Some(1) {
            return Err("worker open timeout");
        }
        Ok(())
    }
    pub fn fence(&mut self) -> Result<()> {
        self.stop.signal()?;
        if os::wait(&[self.process.0], 1000)?.is_none() {
            // Our job contains exactly the process created above. Never target
            // an arbitrary PID, a named system process, or another service.
            drop(self.job.take());
            if os::wait(&[self.process.0], 5000)?.is_none() {
                return Err("unable to fence worker");
            }
        }
        #[cfg(feature = "bench")]
        {
            let mut avail = 0;
            if unsafe {
                PeekNamedPipe(
                    self.status.0,
                    null_mut(),
                    0,
                    null_mut(),
                    &mut avail,
                    null_mut(),
                )
            } != 0
                && avail > 0
            {
                let mut b = [0; 192];
                if let Ok(n) = os::read(self.status.0, &mut b) {
                    if let Ok(s) = core::str::from_utf8(&b[..n]) {
                        os::print(s)
                    }
                }
            }
        }
        Ok(())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.stop.signal();
        drop(self.job.take());
        let _ = os::wait(&[self.process.0], 1500);
    }
}
pub struct Launch {
    pub profile: Profile,
    pub stop: Handle,
    pub ready: Handle,
    pub online: Handle,
    pub beat: Handle,
    pub pipes: Vec<Handle>,
    #[cfg(feature = "bench")]
    pub case: u32,
}
impl Launch {
    pub fn receive() -> Result<Self> {
        let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        let mut pid = 0;
        ok(
            unsafe { GetNamedPipeServerProcessId(input, &mut pid) },
            "private parent",
        )?;
        #[cfg(feature = "windows-service")]
        crate::system::verify_supervisor(pid)?;
        let mut b = [0u8; HEADER];
        if os::read(input, &mut b)? != HEADER || b[..4] != *b"TPW1" || b[4..8] != pid.to_le_bytes()
        {
            return Err("worker ticket");
        }
        let case = u32::from_le_bytes(b[8..12].try_into().unwrap());
        if (!cfg!(feature = "bench") && case != 0) || case > 11 {
            return Err("unknown fixture");
        }
        let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        if !(1..=LIMIT).contains(&n) {
            return Err("invalid launch size");
        }
        let mut raw = vec![0; n];
        if os::read(input, &mut raw)? != n {
            return Err("short launch");
        }
        let profile = Profile::parse(core::str::from_utf8(&raw).map_err(|_| "launch text")?)?;
        let mut handles = Vec::new();
        for part in b[16..].as_chunks::<8>().0 {
            let raw = u64::from_le_bytes(*part) as HANDLE;
            if handles.iter().any(|h: &Handle| h.0 == raw) {
                return Err("duplicate handle");
            }
            handles.push(Handle::take(raw)?);
        }
        let mut it = handles.into_iter();
        Ok(Self {
            profile,
            stop: it.next().unwrap(),
            ready: it.next().unwrap(),
            online: it.next().unwrap(),
            beat: it.next().unwrap(),
            pipes: it.collect(),
            #[cfg(feature = "bench")]
            case,
        })
    }
    pub fn gate(&self, port: u16) -> Result<Ticket> {
        let mut ack = *b"TPP1\0\0";
        ack[4..].copy_from_slice(&port.to_le_bytes());
        os::write(unsafe { GetStdHandle(STD_OUTPUT_HANDLE) }, &ack)?;
        let mut id = [0; 31];
        if os::read(unsafe { GetStdHandle(STD_INPUT_HANDLE) }, &mut id)? != 31
            || self.stop.signaled()?
        {
            return Err("guard did not open");
        }
        Ticket::check(
            port,
            &String::from_utf8(id.to_vec()).map_err(|_| "bad ticket")?,
        )
    }
}
