//! Win32 own-process service, no service creation or configuration calls.
use super::Native;
use crate::{
    contract::Profile,
    lifecycle::{recovery_policy, Intent, Notice, State},
    os::{self, ok, Handle},
    service::{self, Environment},
    Result,
};
use alloc::vec::Vec;
use core::{
    ffi::c_void,
    mem::ManuallyDrop,
    ptr::{null, null_mut},
    sync::atomic::{AtomicPtr, Ordering},
};
use windows_sys::{
    core::w,
    Win32::{Foundation::*, System::Services::*},
};

const NAME: *const u16 = w!("TrayPodsAap");
const MENU: &str = r"\\.\pipe\TrayPods.Aap.2";
static INTENT: Intent = Intent::new();
static SIGNAL: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
struct Service(SC_HANDLE);
impl Drop for Service {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
impl Service {
    fn open() -> Result<Self> {
        let m = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) };
        if m.is_null() {
            return Err("no SCM");
        }
        let m = Self(m);
        let s = unsafe { OpenServiceW(m.0, NAME, SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG) };
        if s.is_null() {
            Err("service identity unavailable")
        } else {
            Ok(Self(s))
        }
    }
    fn owner(&self, pid: u32) -> Result<()> {
        let mut state = SERVICE_STATUS_PROCESS::default();
        ok(
            unsafe {
                QueryServiceStatusEx(
                    self.0,
                    SC_STATUS_PROCESS_INFO,
                    (&raw mut state).cast(),
                    size_of_val(&state) as u32,
                    &mut 0,
                )
            },
            "service status",
        )?;
        if pid <= 4
            || state.dwProcessId != pid
            || state.dwCurrentState != SERVICE_RUNNING
            || state.dwServiceType != SERVICE_WIN32_OWN_PROCESS
        {
            return Err("not running under SCM");
        }
        system(pid)
    }
    fn policy(&self) -> Result<()> {
        let mut buf = vec![0u64; 1024];
        let len = (buf.len() * 8) as u32;
        let raw = buf.as_mut_ptr();
        ok(
            unsafe { QueryServiceConfigW(self.0, raw.cast(), len, &mut 0) },
            "service start policy",
        )?;
        let auto =
            unsafe { (*raw.cast::<QUERY_SERVICE_CONFIGW>()).dwStartType } == SERVICE_AUTO_START;
        ok(
            unsafe {
                QueryServiceConfig2W(
                    self.0,
                    SERVICE_CONFIG_FAILURE_ACTIONS_FLAG,
                    raw.cast(),
                    len,
                    &mut 0,
                )
            },
            "recovery flags",
        )?;
        let errors = unsafe {
            (*raw.cast::<SERVICE_FAILURE_ACTIONS_FLAG>()).fFailureActionsOnNonCrashFailures
        } != 0;
        ok(
            unsafe {
                QueryServiceConfig2W(
                    self.0,
                    SERVICE_CONFIG_FAILURE_ACTIONS,
                    raw.cast(),
                    len,
                    &mut 0,
                )
            },
            "recovery actions",
        )?;
        let cfg = unsafe { &*raw.cast::<SERVICE_FAILURE_ACTIONSW>() };
        let n = cfg.cActions as usize;
        let addr = cfg.lpsaActions as usize;
        if !(2..=5).contains(&n)
            || !cfg.lpsaActions.is_aligned()
            || addr < raw as usize
            || addr.saturating_add(n * size_of::<SC_ACTION>()) > raw as usize + len as usize
        {
            return Err("unbounded recovery");
        }
        let a = unsafe { core::slice::from_raw_parts(cfg.lpsaActions, n) }
            .iter()
            .map(|a| (a.Type, a.Delay))
            .collect::<Vec<_>>();
        if !recovery_policy(auto, errors, &a) {
            return Err("no safe SCM recovery policy");
        }
        Ok(())
    }
}
fn system(pid: u32) -> Result<()> {
    if os::user_session(pid)? != 0 || os::actor(pid)? != "S-1-5-18" {
        return Err("wrong service principal");
    }
    Ok(())
}
pub fn verify_supervisor(parent: u32) -> Result<()> {
    system(os::pid())?;
    if parent == os::pid() {
        return Err("self-issued worker ticket");
    }
    Service::open()?.owner(parent)
}
pub(super) fn can_claim() -> Result<()> {
    if !matches!(INTENT.state(), State::Ready(_)) {
        return Err("stop before change");
    }
    let s = Service::open()?;
    s.owner(os::pid())?;
    s.policy()?;
    let h = SIGNAL.load(Ordering::Acquire);
    if h.is_null() || os::wait(&[h], 0)?.is_some() {
        return Err("power transition");
    }
    Ok(())
}
unsafe extern "system" fn control(code: u32, kind: u32, _: *mut c_void, _: *mut c_void) -> u32 {
    let action = match code {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN | SERVICE_CONTROL_PRESHUTDOWN => {
            Notice::Stop
        }
        SERVICE_CONTROL_POWEREVENT => match kind {
            4 => Notice::Suspend,         // PBT_APMSUSPEND
            6 | 7 | 18 => Notice::Resume, // critical, user and automatic resume
            _ => return ERROR_SUCCESS,
        },
        SERVICE_CONTROL_INTERROGATE => return ERROR_SUCCESS,
        _ => return ERROR_CALL_NOT_IMPLEMENTED,
    };
    if INTENT.notify(action) {
        let h = ManuallyDrop::new(Handle(SIGNAL.load(Ordering::Acquire)));
        if h.0.is_null() || h.signal().is_err() {
            return ERROR_INVALID_HANDLE;
        }
    }
    ERROR_SUCCESS
}
struct Status(SERVICE_STATUS_HANDLE);
impl Status {
    fn set(&self, state: u32, error: u32) -> Result<()> {
        let pending = matches!(state, SERVICE_START_PENDING | SERVICE_STOP_PENDING);
        let status = SERVICE_STATUS {
            dwServiceType: SERVICE_WIN32_OWN_PROCESS,
            dwCurrentState: state,
            dwControlsAccepted: if state == SERVICE_RUNNING {
                SERVICE_ACCEPT_STOP
                    | SERVICE_ACCEPT_SHUTDOWN
                    | SERVICE_ACCEPT_PRESHUTDOWN
                    | SERVICE_ACCEPT_POWEREVENT
            } else {
                0
            },
            dwWin32ExitCode: if error == 0 {
                ERROR_SUCCESS
            } else {
                ERROR_SERVICE_SPECIFIC_ERROR
            },
            dwServiceSpecificExitCode: error,
            dwCheckPoint: u32::from(pending),
            dwWaitHint: if pending { 45000 } else { 0 },
        };
        ok(
            unsafe { SetServiceStatus(self.0, &status) },
            "publish service status",
        )
    }
}

impl Environment for Status {
    type Backend = Native;
    fn open(&self) -> Result<Native> {
        Native::open()
    }
    fn plan(&self, io: &Native) -> Result<Profile> {
        Service::open()?.policy()?;
        io.store.profile()
    }
    fn serving(&self) -> Result<()> {
        self.set(SERVICE_RUNNING, 0)
    }
    fn stopping(&self) {
        let _ = self.set(SERVICE_STOP_PENDING, 0);
    }
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut *mut u16) {
    let h = unsafe { RegisterServiceCtrlHandlerExW(NAME, Some(control), null()) };
    if h.is_null() {
        return;
    }
    let status = Status(h);
    let signal = ManuallyDrop::new(Handle(SIGNAL.load(Ordering::Acquire)));
    let done = status
        .set(SERVICE_START_PENDING, 0)
        .and_then(|_| system(os::pid()))
        .and_then(|_| service::serve(&status, &INTENT, &signal, MENU));
    let code = match done {
        Ok(()) => 0,
        Err("manual binding retained" | "driver changed by owner") => 3,
        Err("recovery pending" | "recovery pending at shutdown" | "startup rollback pending") => 4,
        Err("worker stopped unexpectedly") => 5,
        Err(super::registry::WAIT) => 6,
        Err(_) => 1,
    };
    // Final notification is issued only after all jobs, files and state
    // handles have left scope. Never call SetServiceStatus again afterwards.
    let _ = status.set(SERVICE_STOPPED, code);
}
pub fn dispatch() -> Result<()> {
    let signal = Handle::event(true)?;
    SIGNAL.store(signal.0, Ordering::Release);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: NAME.cast_mut(),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW::default(),
    ];
    let dispatched = unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) };
    SIGNAL.store(null_mut(), Ordering::Release);
    ok(dispatched, "not invoked by SCM")
}
