//! Two real lab processes, one short-lived, local-only pipe. No SCM or adapter.
use super::*;
use crate::os;
use std::{
    env,
    os::windows::process::CommandExt,
    process::{self, Child, Command, Stdio},
    ptr::null,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED},
    Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX,
    },
    System::{
        Pipes::*,
        IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
    },
};

const PARENT: &str = "TRAYPODS_LOCAL_BROKER_PARENT";
fn name(parent: u32, child: u32) -> Vec<u16> {
    os::wide(&format!(r"\\.\pipe\TrayPods.lab.pair.{parent}.{child}"))
}
fn accept(server: &Handle, expected: u32) -> bool {
    let event = Handle::event().unwrap();
    let mut ov = OVERLAPPED {
        hEvent: event.0,
        ..Default::default()
    };
    let mut n = 0;
    if unsafe { ConnectNamedPipe(server.0, &mut ov) } == 0 {
        match unsafe { GetLastError() } {
            ERROR_PIPE_CONNECTED => {}
            ERROR_IO_PENDING => {
                if !event.wait(8000) {
                    unsafe {
                        CancelIoEx(server.0, &ov);
                        GetOverlappedResult(server.0, &ov, &mut n, 1);
                    }
                    return false;
                }
                if unsafe { GetOverlappedResult(server.0, &ov, &mut n, 1) } == 0 {
                    return false;
                }
            }
            _ => return false,
        }
    }
    let mut client = 0;
    unsafe { GetNamedPipeClientProcessId(server.0, &mut client) != 0 && client == expected }
}
fn serve(parent: u32) {
    let path = name(parent, process::id());
    let h = Handle::from(unsafe {
        CreateNamedPipeW(
            path.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            4096,
            4096,
            200,
            null(),
        )
    })
    .unwrap();
    assert!(accept(&h, parent));
    let io = DeviceIo(h);
    let mut rig = call::prepared().unwrap();
    let allowed = Pair::new(lab::ADDR, 0x200a).unwrap();
    let deadline = Stop::new(4500).unwrap();
    let mut buf = [0; LIMIT];
    let mut session = None;
    for i in 0..32 {
        let msg = read(&io, &deadline, &mut buf).unwrap();
        let t = 2 + i * 32;
        for now in t..t + 24 {
            rig.step(&[], now).unwrap();
        }
        let reply = match session {
            Some(id) => rig.menu_message(id, t + 24, msg).unwrap(),
            None => {
                let (id, reply) = rig.open_menu(&[allowed], t + 24, msg).unwrap();
                session = Some(id);
                reply
            }
        };
        let core = rig.attached().unwrap();
        write(&io, &deadline, &reply).unwrap();
        if core.transport.peers[0].commands == 1
            && core.snapshot(lab::ADDR, 0x200a).mode == Some(Wire::Cancel)
        {
            assert_eq!(core.transport.peers[1].commands, 0);
            // Wait for the reader to close before releasing the last message.
            assert!(read(&io, &deadline, &mut buf).is_err());
            assert!(!deadline.stopped());
            rig.close_menu(session.unwrap());
            assert_eq!(rig.menu_count(), 0);
            rig.close().unwrap();
            return;
        }
    }
    panic!("broker did not confirm");
}
struct TestWorker(Child);
impl Drop for TestWorker {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}
#[test]
fn local_broker_confirms_from_another_process() {
    if let Ok(pid) = env::var(PARENT) {
        return serve(pid.parse().unwrap());
    }
    let parent = process::id();
    let mut worker=TestWorker(Command::new(env::current_exe().unwrap())
        .args(["--exact","noise::control::bridge::tests::process::local_broker_confirms_from_another_process","--test-threads=1","--nocapture"])
        .env(PARENT,parent.to_string()).creation_flags(0x0800_0000)
        .stdin(Stdio::null()).stdout(Stdio::null()).spawn().unwrap());
    let id = worker.0.id();
    let path = name(parent, id);
    let start = Instant::now();
    let io = loop {
        if let Some(io) = wpods::tests::process_client(&path, id) {
            break io;
        }
        let err = unsafe { GetLastError() };
        let status = worker.0.try_wait().unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(12) && status.is_none(),
            "wait failed {err}, child {status:?}"
        );
        thread::sleep(Duration::from_millis(5));
    };
    let p = Pair::new(lab::ADDR, 0x200a).unwrap();
    let d = max();
    let job = Job::spawn(Target::new(&d).unwrap(), move |_, s| {
        exchange(&io, p, s, &|| true)
    })
    .unwrap();
    until(|| job.current() == Some(Reading::Known(Mode::Transparent)));
    assert!(job.start(&d, Mode::Cancel));
    until(|| job.done());
    assert_eq!(job.finish(), Some(Mode::Cancel));
    let start = Instant::now();
    loop {
        if let Some(exit) = worker.0.try_wait().unwrap() {
            assert!(exit.success(), "lab worker failed: {exit}");
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(3));
        thread::sleep(Duration::from_millis(5));
    }
}
