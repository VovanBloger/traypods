//! Protocol tests use only a process-local simulator on an ephemeral port.
//! No live ADB server is required by the ordinary test suite.
use super::*;
use crate::station::{self, ControlLink, Probe, Station};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
const PEER: &str = "192.168.7.16:5555";
const SELECT: &str = "host:transport:192.168.7.16:5555";
fn limit() -> Stop {
    Stop::new(3500).unwrap()
}
fn listen() -> (Client, TcpListener) {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = l.local_addr().unwrap().port();
    assert_ne!(port, PORT);
    l.set_nonblocking(true).unwrap();
    let mut client = Client::local();
    client.port = port;
    (client, l)
}
fn accept(l: &TcpListener) -> TcpStream {
    let start = Instant::now();
    let s = loop {
        match l.accept() {
            Ok((s, addr)) => {
                assert!(addr.ip().is_loopback());
                break s;
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(start.elapsed() < Duration::from_secs(4));
                thread::sleep(Duration::from_millis(2));
            }
            Err(err) => panic!("{err}"),
        }
    };
    s.set_nonblocking(false).unwrap();
    s.set_nodelay(true).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
    s.set_write_timeout(Some(Duration::from_secs(4))).unwrap();
    s
}
fn serve(f: impl FnOnce(TcpStream) + Send + 'static) -> (Client, JoinHandle<()>) {
    let (c, l) = listen();
    (c, thread::spawn(move || f(accept(&l))))
}
fn get(s: &mut TcpStream) -> String {
    let mut len = [0; 4];
    s.read_exact(&mut len).unwrap();
    let len = usize::from_str_radix(std::str::from_utf8(&len).unwrap(), 16).unwrap();
    let mut data = vec![0; len];
    s.read_exact(&mut data).unwrap();
    String::from_utf8(data).unwrap()
}
fn selected(s: &mut TcpStream) {
    assert_eq!(get(s), SELECT);
    for part in [b"O", b"K", b"A", b"Y"] {
        s.write_all(part).unwrap();
        thread::sleep(Duration::from_millis(2));
    }
}
#[test]
fn rejects_unrelated_targets_and_empty_commands() {
    for addr in [
        "",
        "127.0.0.1:5555",
        "8.8.8.8:5555",
        "192.168.1.1:5037",
        "192.168.0.6:5555:other",
        "10.0.0.2:5555\0",
        "[::1]:5555",
    ] {
        assert!(!target_ok(addr));
    }
    assert!(target_ok(PEER));
    let (client, l) = listen();
    for cmd in ["", "invalid\0tail", &"x".repeat(4089)] {
        assert!(client.shell(PEER, cmd, &limit()).is_none());
    }
    let cancelled = limit();
    cancelled.cancel();
    assert!(client.shell(PEER, "test", &cancelled).is_none());
    assert!(l.accept().is_err());
}
#[test]
fn no_server_classifies_without_launching_anything() {
    let (c, l) = listen();
    drop(l);
    let since = Instant::now();
    let rc = Wire::dial(c.port, &Stop::new(600).unwrap()).err();
    println!("Refused local port after {:?}", since.elapsed());
    assert_eq!(rc, Some(WSAECONNREFUSED));
    assert!(c.open(&limit()).is_none());
}
#[test]
fn cold_start_opens_once_and_a_warm_server_is_never_restarted() {
    let (client, l) = listen();
    let addr = l.local_addr().unwrap();
    drop(l);
    let mut listener = None;
    let stop = limit();
    let w = client
        .open_with(&stop, || {
            let l = TcpListener::bind(addr).unwrap();
            l.set_nonblocking(true).unwrap();
            listener = Some(l);
            true
        })
        .expect("cold startup");
    let l = listener.unwrap();
    let _first = accept(&l);
    drop(w);
    let _next = client
        .open_with(&stop, || panic!("existing server must not be restarted"))
        .unwrap();
    let _second = accept(&l);
    stop.cancel();
    assert!(client.open_with(&stop, || panic!("cancelled")).is_none());
}
#[test]
fn requires_an_actual_adb_server_before_contacting_a_device() {
    for (reply, ok) in [
        (b"OKAY00040029".as_slice(), true),
        (b"OKAY0004nope", false),
        (b"HTTP/1.1", false),
        (b"FAIL0000", false),
    ] {
        let (client, server) = serve(move |mut s| {
            assert_eq!(get(&mut s), "host:version");
            s.write_all(reply).unwrap();
        });
        assert_eq!(client.ready(&limit()), ok);
        server.join().unwrap();
    }
}
#[test]
fn addressed_host_commands_handle_partial_lengths() {
    for (op, req) in [
        (Operation::Connect, "host:connect:192.168.7.16:5555"),
        (Operation::State, "host-serial:192.168.7.16:5555:get-state"),
        (Operation::Disconnect, "host:disconnect:192.168.7.16:5555"),
    ] {
        let (c, server) = serve(move |mut s| {
            assert_eq!(get(&mut s), req);
            for part in [b"OKAY00".as_slice(), b"06de", b"vice"] {
                s.write_all(part).unwrap();
                thread::sleep(Duration::from_millis(3));
            }
        });
        assert_eq!(c.host(op, PEER, &limit()).unwrap(), b"device");
        server.join().unwrap();
    }
}
#[test]
fn host_rejects_bad_or_incomplete_replies() {
    for reply in [
        b"FAIL0006device".as_slice(),
        b"OKA",
        b"OKAY00G4",
        b"OKAYffFF",
        b"OKAY0006dev",
        b"OKAY+002ok",
    ] {
        let (c, server) = serve(move |mut s| {
            get(&mut s);
            s.write_all(reply).unwrap()
        });
        assert!(c.host(Operation::State, PEER, &limit()).is_none());
        server.join().unwrap();
    }
}
#[test]
fn failed_selection_never_sends_a_command_or_reconnects() {
    let (client, l) = listen();
    let server = thread::spawn(move || {
        let mut s = accept(&l);
        assert_eq!(get(&mut s), SELECT);
        s.write_all(b"FAIL0007offline").unwrap();
        assert!(!matches!(s.read(&mut [0]), Ok(1)));
        assert!(l.accept().is_err());
    });
    assert!(client.shell(PEER, "fixture", &limit()).is_none());
    server.join().unwrap();
}
#[test]
fn actual_identity_parser_over_a_fragmented_legacy_channel() {
    for (address, expected) in [
        ("02:00:00:00:00:02", Probe::Verified),
        ("02:00:00:00:00:03", Probe::Wrong),
    ] {
        let (client, server) = serve(move |mut s| {
            selected(&mut s);
            assert_eq!(get(&mut s), format!("shell:{}", station::IDENT));
            s.write_all(format!("OKAY{address}\r\r\n").as_bytes())
                .unwrap();
            s.write_all(b"Yandex Station Mini 2\0").unwrap()
        });
        let mini = Station {
            adb: client,
            serial: PEER.into(),
            mac: "02:00:00:00:00:02".into(),
        };
        assert_eq!(mini.probe(&limit(), 2500), expected);
        server.join().unwrap();
    }
}

#[test]
fn reads_bounded_shell_output_without_the_host_length_prefix() {
    for count in [0, 1, MAX_REPLY, MAX_REPLY + 1] {
        let (client, server) = serve(move |mut s| {
            selected(&mut s);
            assert_eq!(get(&mut s), "shell:set -- fixture\nтест");
            s.write_all(b"OKAY").unwrap();
            s.write_all(&vec![0x5a; count]).unwrap();
        });
        let output = client.shell(PEER, "set -- fixture\nтест", &limit());
        if count > MAX_REPLY {
            assert!(output.is_none())
        } else {
            assert_eq!(output.unwrap(), vec![0x5a; count])
        }
        server.join().unwrap();
    }
}
#[test]
fn player_holds_one_stream_and_closes_it_on_drop() {
    let (client, server) = serve(move |mut s| {
        selected(&mut s);
        assert_eq!(get(&mut s), "shell:fixture-pulse");
        s.write_all(b"OKAY\r\nOPEN\r\r\n").unwrap();
        for _ in 0..6 {
            let mut buf = [0; 5];
            s.read_exact(&mut buf).unwrap();
            assert_eq!(&buf, b"KEEP\n");
            s.write_all(b"HE").unwrap();
            thread::sleep(Duration::from_millis(2));
            s.write_all(b"LD\r\r\n").unwrap()
        }
        assert_eq!(s.read(&mut [0]).unwrap(), 0);
    });
    let mut s = client.stream(PEER, "fixture-pulse", &limit()).unwrap();
    for _ in 0..6 {
        assert!(s.keep(&limit()))
    }
    let ct = limit();
    ct.cancel();
    assert!(!s.keep(&ct));
    drop(s);
    server.join().unwrap();
}
#[test]
fn no_lease_on_broken_or_malformed_ack() {
    for ack in [
        b"HELD".as_slice(),
        b"",
        b"wrong\n",
        b"\n\n\n\nHELD\n",
        b"HELD \0\n",
        &[b'z'; 70],
    ] {
        let (client, server) = serve(move |mut s| {
            selected(&mut s);
            get(&mut s);
            s.write_all(b"OKAYOPEN\n").unwrap();
            let mut b = [0; 5];
            s.read_exact(&mut b).unwrap();
            s.write_all(ack).unwrap();
        });
        let mut s = client.stream(PEER, "fixture", &limit()).unwrap();
        assert!(!s.keep(&limit()));
        server.join().unwrap();
    }
}
#[test]
fn timeout_and_cancellation_interrupt_a_stalled_read() {
    for interrupt in [false, true] {
        let (client, server) = serve(move |mut s| {
            selected(&mut s);
            get(&mut s);
            s.write_all(b"OKAYOPEN\n").unwrap();
            let mut b = [0; 5];
            s.read_exact(&mut b).unwrap();
            assert_eq!(s.read(&mut [0]).unwrap(), 0);
        });
        let mut s = client.stream(PEER, "fixture", &limit()).unwrap();
        let stop = Stop::new(if interrupt { 5000 } else { 120 }).unwrap();
        let timer = stop.clone();
        let start = Instant::now();
        let interruptor = thread::spawn(move || {
            if interrupt {
                thread::sleep(Duration::from_millis(75));
                timer.cancel();
            }
        });
        assert!(!s.keep(&stop));
        assert!(stop.stopped());
        assert!(start.elapsed() < Duration::from_millis(1300));
        drop(s);
        interruptor.join().unwrap();
        server.join().unwrap();
    }
}
fn verified_pair(stop: &Stop) -> Station {
    let binding = crate::profile::owner().unwrap();
    let mac = binding.mac.clone();
    let serial = format!("{}:5555", binding.address);
    let mini = Station {
        adb: Client::local(),
        serial,
        mac,
    };
    let state = mini.adb.host(Operation::State, &mini.serial, stop).unwrap();
    assert_eq!(state.trim_ascii(), b"device");
    assert_eq!(mini.probe(stop, 1200), Probe::Verified);
    mini
}

#[test]
#[ignore = "inspect only the current Mini 2 player's mode on the verified existing transport"]
fn player_mode_read_only() {
    let stop = limit();
    let mini = verified_pair(&stop);
    let reader = r#"p=$(pidof bluealsa-aplay)
case "$p" in ''|*[!0-9]*) exit 1;; esac
case "$(tr '\000' ' ' <"/proc/$p/cmdline")" in
  '/usr/bin/bluealsa-aplay -M disable -S --pcm-buffer-time=60000 --pcm-period-time=20000 ') echo short;;
  '/usr/bin/bluealsa-aplay -M disable -S ') echo stock;;
  *) exit 1;;
esac"#;
    let reply = mini.shell(reader, &stop).unwrap();
    match reply.trim_ascii() {
        b"short" => println!("player=60/20"),
        b"stock" => println!("player=stock"),
        _ => panic!("unexpected player on speaker"),
    }
}
#[test]
#[ignore = "checks identity and an isolated echo channel on the already linked Mini; no radio, player or routing calls"]
fn paired_station_read_only() {
    let stop = Stop::new(7500).unwrap();
    let mini = verified_pair(&stop);
    assert!(mini.adb.ready(&stop));
    for _ in 0..2 {
        let mut pulse=mini.stream("stty -echo 2>/dev/null; echo OPEN; while IFS= read -r line; do [ \"$line\" = KEEP ] || break; echo HELD; done",&stop).unwrap();
        for _ in 0..6 {
            assert!(pulse.keep(&stop))
        }
    }
    assert_eq!(mini.probe(&stop, 1200), Probe::Verified);
    println!("Verified Mini 2, two echo streams and 12 acknowledgements.");
}
