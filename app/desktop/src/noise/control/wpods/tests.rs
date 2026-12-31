//! Real Win32 message framing on test-only local pipes. No Bluetooth calls.
use super::super::Reading;
use super::*;
use crate::os;
use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const ADDR: u64 = 0xaabb_ccdd_eeff;
pub(in crate::noise::control) fn fixture() -> (Handle, Vec<u16>) {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let path = os::wide(&format!(
        r"\\.\pipe\TrayPods.control.test.{}.{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let pipe = Handle::from(unsafe {
        CreateNamedPipeW(
            path.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            32768,
            32768,
            250,
            null(),
        )
    })
    .unwrap();
    (pipe, path)
}
#[cfg(feature = "airpods-bridge-lab")]
pub(in crate::noise::control) fn process_client(path: &[u16], pid: u32) -> Option<DeviceIo> {
    assert_eq!(path.last(), Some(&0));
    connect(path.as_ptr(), || Some(pid)).ok()
}
pub(in crate::noise::control) fn client(path: &[u16]) -> DeviceIo {
    connect(path.as_ptr(), || Some(std::process::id())).unwrap()
}
pub(in crate::noise::control) fn receive(server: &Handle) -> Vec<u8> {
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        let mut n = 0;
        if unsafe { PeekNamedPipe(server.0, null_mut(), 0, null_mut(), &mut n, null_mut()) } == 0 {
            return vec![];
        }
        if n > 0 {
            break;
        }
        assert!(Instant::now() < end, "peer did not send anything");
        thread::sleep(Duration::from_millis(2));
    }
    let mut buf = [0; 512];
    let mut n = 0;
    assert_ne!(
        unsafe { ReadFile(server.0, buf.as_mut_ptr(), 512, &mut n, null_mut()) },
        0
    );
    buf[..n as usize].to_vec()
}
pub(in crate::noise::control) fn send(server: &Handle, msg: &[u8]) {
    let mut n = 0;
    assert_ne!(
        unsafe { WriteFile(server.0, msg.as_ptr(), msg.len() as u32, &mut n, null_mut()) },
        0
    );
    assert_eq!(n, msg.len() as u32);
}
fn report(mode: u8) -> [u8; 12] {
    [0, 4, 0, 4, 0, 9, 0, 13, mode, 0, 0, 0]
}
fn opening(server: &Handle) {
    assert_eq!(
        receive(server),
        [b'A', b'P', 0xff, 0xee, 0xdd, 0xcc, 0xbb, 0xaa, 0, 0]
    );
    send(server, &[2, 0, 0, 0, 0]);
    send(server, &[3, 0]);
    assert_eq!(
        receive(server),
        [0, 0, 4, 0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    send(server, &[0, 0, 0, 4, 0, 2, 0, 2, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        receive(server),
        [4, 0, 4, 0, 77, 0, 255, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(receive(server), [4, 0, 4, 0, 15, 0, 255, 255, 255, 255]);
}

fn pair(
    same: impl Fn() -> bool + Send + 'static,
) -> (Handle, Arc<Shared>, thread::JoinHandle<Result<Mode>>) {
    let (server, path) = fixture();
    let io = client(&path);
    let state = Arc::new(Shared::new(7500).unwrap());
    let s = state.clone();
    (
        server,
        state,
        thread::spawn(move || exchange(&io, ADDR, &s, &same)),
    )
}
fn await_reading(state: &Shared, value: Reading) {
    let end = Instant::now() + Duration::from_secs(2);
    while state.current() != Some(value) {
        assert!(Instant::now() < end, "expected {value:?}");
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn untrusted_or_replaced_owner_receives_no_address() {
    for changed in [false, true] {
        let (server, path) = fixture();
        let count = std::cell::Cell::new(0);
        let result = connect(path.as_ptr(), || {
            let first = count.replace(1) == 0;
            Some(std::process::id() + u32::from(!first || !changed))
        });
        assert!(matches!(result, Err(Failure::Invalid)));
        assert!(receive(&server).is_empty());
    }
}
#[test]
fn open_failure_ends_before_handshake() {
    for (msg, kind) in [
        (&[2, 170, 0, 0, 0][..], Failure::Busy),
        (&[2, 143, 4, 0, 0], Failure::Gone),
        (&[2, 0], Failure::Invalid),
        (&[0, 0, 0, 0, 0], Failure::Invalid),
    ] {
        let (server, _, job) = pair(|| true);
        assert_eq!(receive(&server).len(), 10);
        send(&server, msg);
        assert_eq!(job.join().unwrap(), Err(kind));
        assert!(receive(&server).is_empty());
    }
}
#[test]
fn real_message_boundaries_and_no_unrelated_settings_for_all_three_modes() {
    for (wanted, b) in [(Mode::Off, 1), (Mode::Cancel, 2), (Mode::Transparent, 3)] {
        let (server, state, job) = pair(|| true);
        opening(&server);
        assert!(!state.ask(wanted));
        send(&server, &[0, 4, 0, 4, 0, 8, 0, 0]);
        send(&server, &report(4));
        await_reading(&state, Reading::Adaptive);
        assert!(state.ask(wanted));
        assert_eq!(receive(&server), [4, 0, 4, 0, 9, 0, 13, b, 0, 0, 0]);
        send(&server, &report(4));
        send(&server, &report(b));
        assert_eq!(job.join().unwrap(), Ok(wanted));
        assert!(receive(&server).is_empty());
    }
}
#[test]
fn physical_button_updates_the_visible_check_without_writing() {
    let (server, state, job) = pair(|| true);
    opening(&server);
    for mode in [Mode::Cancel, Mode::Off, Mode::Transparent] {
        send(&server, &report(mode as u8));
        await_reading(&state, Reading::Known(mode));
    }
    assert!(state.ask(Mode::Transparent));
    assert_eq!(job.join().unwrap(), Ok(Mode::Transparent));
    assert!(receive(&server).is_empty());
}
#[test]
fn cancel_before_reply_releases_the_pipe_and_interrupts_io() {
    let (server, state, job) = pair(|| true);
    assert_eq!(receive(&server).len(), 10);
    let start = Instant::now();
    state.cancel();
    assert!(job.join().unwrap().is_err());
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(receive(&server).is_empty());
}
#[test]
fn changed_endpoint_never_gets_a_command() {
    let n = AtomicU32::new(0);
    let (server, state, job) = pair(move || n.fetch_add(1, Ordering::Relaxed) == 0);
    opening(&server);
    send(&server, &report(1));
    await_reading(&state, Reading::Known(Mode::Off));
    assert!(state.ask(Mode::Cancel));
    assert_eq!(job.join().unwrap(), Err(Failure::Gone));
    assert!(receive(&server).is_empty());
}
#[test]
fn malformed_overlong_and_voice_messages_close_without_writing() {
    for msg in [
        &report(99)[..],
        &report(1)[..10],
        &[3, 1],
        &[1, 143, 4, 0, 0],
        &[5, 0],
        &[0; LIMIT + 1],
    ] {
        let (server, state, job) = pair(|| true);
        opening(&server);
        send(&server, msg);
        assert!(job.join().unwrap().is_err());
        assert!(!state.ask(Mode::Cancel));
        assert!(receive(&server).is_empty());
    }
}
#[test]
fn report_before_command_and_old_mode_after_do_not_acknowledge_it() {
    let (server, state, job) = pair(|| true);
    opening(&server);
    send(&server, &report(2));
    send(&server, &report(1));
    await_reading(&state, Reading::Known(Mode::Off));
    assert!(state.ask(Mode::Cancel));
    assert_eq!(receive(&server), [4, 0, 4, 0, 9, 0, 13, 2, 0, 0, 0]);
    send(&server, &report(1));
    send(&server, &[1, 0, 0, 0, 0]);
    assert!(job.join().unwrap().is_err());
    assert!(receive(&server).is_empty());
}
#[test]
fn no_automatic_retry_on_timeout_or_closed_menu() {
    for cancel in [true, false] {
        let (server, state, job) = pair(|| true);
        opening(&server);
        send(&server, &report(1));
        await_reading(&state, Reading::Known(Mode::Off));
        if cancel {
            state.cancel();
        } else {
            assert!(state.ask(Mode::Transparent));
            assert_eq!(receive(&server), [4, 0, 4, 0, 9, 0, 13, 3, 0, 0, 0]);
        }
        assert!(job.join().unwrap().is_err());
        assert!(receive(&server).is_empty());
    }
}

fn through_job(
    server: &Handle,
    io: DeviceIo,
    raw: bool,
    device: &crate::devices::Device,
) -> super::super::Job {
    use super::super::{Job, Target};
    let target = Target::new(device).unwrap();
    let worker = Job::spawn(target, move |_, state| {
        if raw {
            stream::exchange(&io, Framing::Direct, state, &|| true)
        } else {
            exchange(&io, ADDR, state, &|| true)
        }
    })
    .unwrap();
    if raw {
        assert_eq!(
            receive(server),
            [0, 0, 4, 0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(receive(server), [4, 0, 4, 0, 15, 0, 255, 255, 255, 255]);
    } else {
        opening(server);
    }
    worker
}

#[test]
fn direct_and_service_jobs_wait_for_the_new_report_without_stealing_the_endpoint() {
    use super::super::tests::{max, until};
    for raw in [true, false] {
        let dev = max();
        let (server, path) = fixture();
        let io = client(&path);
        let worker = through_job(&server, io, raw, &dev);
        let prefix = usize::from(raw);
        assert!(worker.current().is_none());
        send(&server, &report(2)[prefix..]);
        until(|| worker.current() == Some(Reading::Known(Mode::Cancel)));
        send(&server, &report(1)[prefix..]);
        until(|| worker.current() == Some(Reading::Known(Mode::Off)));
        thread::sleep(Duration::from_millis(15)); // idle, an overlapped read may now be outstanding
        assert!(worker.start(&dev, Mode::Transparent));
        assert!(!worker.start(&dev, Mode::Cancel));
        assert_eq!(receive(&server), [4, 0, 4, 0, 9, 0, 13, 3, 0, 0, 0]);
        send(&server, &report(2)[prefix..]);
        assert!(!worker.done());
        send(&server, &report(3)[prefix..]);
        until(|| worker.done());
        assert_eq!(worker.finish(), Some(Mode::Transparent));
        assert!(receive(&server).is_empty());
    }
}
#[test]
fn no_confirmation_from_a_closed_raw_link_and_no_command_on_dismiss() {
    use super::super::tests::{max, until};
    for submit in [false, true] {
        let dev = max();
        let (server, path) = fixture();
        let worker = through_job(&server, client(&path), true, &dev);
        send(&server, &report(2)[1..]);
        until(|| worker.current().is_some());
        if submit {
            assert!(worker.start(&dev, Mode::Off));
            assert_eq!(receive(&server), [4, 0, 4, 0, 9, 0, 13, 1, 0, 0, 0]);
            drop(server);
            until(|| worker.done());
            assert!(worker.finish().is_none());
        } else {
            drop(worker);
            assert!(receive(&server).is_empty());
        }
    }
}

#[test]
fn early_mode_is_preserved_while_unrelated_settings_are_ignored() {
    let (server, state, job) = pair(|| true);
    assert_eq!(receive(&server).len(), 10);
    send(&server, &[2, 0, 0, 0, 0]);
    assert_eq!(receive(&server).len(), 16);
    send(&server, &report(3));
    assert_eq!(receive(&server).len(), 14);
    assert_eq!(receive(&server).len(), 10);
    await_reading(&state, Reading::Known(Mode::Transparent));
    send(&server, &[0, 4, 0, 4, 0, 9, 0, 12, 2, 0, 0, 0]);
    assert!(state.ask(Mode::Transparent));
    assert_eq!(job.join().unwrap(), Ok(Mode::Transparent));
    assert!(receive(&server).is_empty());
}
