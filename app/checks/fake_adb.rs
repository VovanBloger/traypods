//! Stub for the child-process protocol. Only recognizes dummy serials and
//! test addresses. Never opens a network connection or executes the payload.
use std::io::{self, BufRead, Write};
const PHONE: &str = "02:00:00:00:00:02";
const RADIO: &str = "02_00_00_00_00_01";
const ROOT: &str = "/tmp/mini2-play-0123456789abcdef0123456789abcdef";

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["-s", "192.0.2.77:5555", "get-state"] {
        println!("device");
        return;
    }
    if args == ["disconnect", "192.0.2.77:5555"] {
        println!("disconnected 192.0.2.77:5555");
        return;
    }
    assert_eq!(args.len(), 4);
    assert_eq!(&args[0..3], &["-s", "fixture-only", "shell"]);
    let command = &args[3];
    if command == "cat /sys/class/net/wlan0/address /proc/device-tree/model" {
        print!("{PHONE}\r\r\nYandex Station Mini 2\0");
    } else if command.starts_with("set -- ") {
        for (op, response) in [("start", "requested"), ("connect", "connected")] {
            let expected = format!(
                "set -- {PHONE} {RADIO} {op}\n{}",
                include_str!("../radio/bluetooth.sh").replace('\r', "")
            );
            if command == &expected {
                print!("{response}\r\r\n");
                return;
            }
        }
        std::process::exit(2)
    } else if command.starts_with("nohup ") {
        let payload = include_str!("../radio/short-buffer.sh")
            .replace('\r', "")
            .replace('\'', "'\\''");
        assert!(command.starts_with(&format!(
            "nohup setsid /bin/sh -c '{payload}' mini2 {PHONE} 02:00:00:00:00:01 {ROOT} "
        )));
        assert!(command.ends_with(&format!("[ -d {ROOT} ] && echo ARMED")));
        print!("ARMED\r\r\n");
    } else if command.starts_with(&format!("cd {ROOT} || exit 1;")) {
        assert!(command.contains("echo OPEN;") && command.contains("echo HELD"));
        let mut out = io::stdout().lock();
        out.write_all(b"\r\nOPEN\r\r\n").unwrap();
        out.flush().unwrap();
        for line in io::stdin().lock().lines() {
            assert_eq!(line.unwrap(), "KEEP");
            out.write_all(b"HELD\r\r\n").unwrap();
            out.flush().unwrap();
        }
    } else if command.starts_with(&format!("if [ -d {ROOT} ]; then : >{ROOT}/finish;")) {
        assert!(command.ends_with("echo RELEASED"));
        print!("RELEASED\r\r\n");
    } else if command == "fixture:hang" {
        std::thread::sleep(std::time::Duration::from_secs(12))
    } else if command == "fixture:large" {
        for _ in 0..20 {
            io::stdout().write_all(&[b'x'; 4096]).unwrap();
        }
    } else {
        std::process::exit(3)
    }
}
