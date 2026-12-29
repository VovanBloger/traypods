//! Local message pipe, never an actual Bluetooth interface.
use super::*;
use crate::noise::Mode;
use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::Pipes::*;

fn fixture() -> (Handle, DeviceIo) {
    static ID: AtomicU32 = AtomicU32::new(0);
    let path = os::wide(&format!(
        r"\\.\pipe\TrayPodsMaxTest-{}-{}",
        std::process::id(),
        ID.fetch_add(1, Ordering::Relaxed)
    ));
    let server = Handle::from(unsafe {
        CreateNamedPipeW(
            path.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            4096,
            4096,
            1000,
            null(),
        )
    })
    .unwrap();
    let client = DeviceIo::open(&path).unwrap();
    assert_ne!(
        unsafe { SetNamedPipeHandleState(client.0 .0, &PIPE_READMODE_MESSAGE, null(), null()) },
        0
    );
    (server, client)
}

fn wait_for(mut condition: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(2);
    while !condition() {
        assert!(Instant::now() < end, "fixture timeout");
        thread::sleep(Duration::from_millis(2))
    }
}

#[test]
fn full_duplex_fixture_receives_only_session_and_notification_requests() {
    let (server, client) = fixture();
    let stop = Stop::new(6500).unwrap();
    let slot = Arc::new(Slot::default());
    let s = stop.clone();
    let data = slot.clone();
    let worker = thread::spawn(move || {
        let _ = client.receive(&s, &data);
        data.clear()
    });
    let hello: &[u8] = &[0, 0, 4, 0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for expected in [hello, &[4, 0, 4, 0, 15, 0, 255, 255, 255, 255]] {
        let mut buf = [0u8; 32];
        let mut n = 0;
        assert_ne!(
            unsafe { ReadFile(server.0, buf.as_mut_ptr(), 32, &mut n, null_mut()) },
            0
        );
        assert_eq!(&buf[..n as usize], expected);
    }
    for (code, want) in [
        (2, Some(Mode::Cancel)),
        (3, Some(Mode::Transparent)),
        (1, Some(Mode::Off)),
        (255, None),
        (2, Some(Mode::Cancel)),
    ] {
        let event: [u8; 11] = [4, 0, 4, 0, 9, 0, 13, code, 0, 0, 0];
        let mut n = 0;
        assert_ne!(
            unsafe { WriteFile(server.0, event.as_ptr(), 11, &mut n, null_mut()) },
            0
        );
        wait_for(|| slot.current() == want);
    }
    let mut available = 1;
    assert_ne!(
        unsafe {
            PeekNamedPipe(
                server.0,
                null_mut(),
                0,
                null_mut(),
                &mut available,
                null_mut(),
            )
        },
        0
    );
    assert_eq!(available, 0);
    stop.cancel();
    wait_for(|| worker.is_finished());
    worker.join().unwrap();
    assert_eq!(slot.current(), None);
}
#[test]
fn silent_or_lost_session_ends_without_a_mode() {
    for disconnect in [false, true] {
        let (server, client) = fixture();
        let slot = Slot::default();
        if disconnect {
            drop(server)
        }
        let start = Instant::now();
        assert_eq!(client.receive(&Stop::new(130).unwrap(), &slot), None);
        assert_eq!(slot.current(), None);
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
