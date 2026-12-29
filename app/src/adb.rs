//! Narrow client of the existing local ADB server. Only the Mini 2 chosen
//! by station.rs is addressable. This never opens an adbd port directly.
use super::{addr, Winsock};
#[cfg(test)]
#[path = "adb_tests.rs"]
mod tests;
use crate::{
    child::Child,
    os::{bytes, Stop},
};
use alloc::vec::Vec;
use core::{
    net::Ipv4Addr,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::Networking::WinSock::*;

const PORT: u16 = 5037;
const MAX_REPLY: usize = 65536;
const POLL_MS: u32 = 32;
static STARTING: AtomicBool = AtomicBool::new(false);

// A Winsock reference belongs to each active socket, including the whole
// life of a long-lived player session. Startup may overlap mDNS discovery.
struct Wire(SOCKET, Winsock);
impl Drop for Wire {
    fn drop(&mut self) {
        unsafe {
            closesocket(self.0);
        }
    }
}
impl Wire {
    fn dial(port: u16, stop: &Stop) -> Result<Self, i32> {
        if stop.stopped() {
            return Err(WSAETIMEDOUT);
        }
        unsafe {
            let code = WSAStartup(0x202, &mut WSADATA::default());
            if code != 0 {
                return Err(code);
            }
            let wsa = Winsock;
            let handle = WSASocketW(
                AF_INET as _,
                SOCK_STREAM,
                IPPROTO_TCP,
                null(),
                0,
                WSA_FLAG_NO_HANDLE_INHERIT,
            );
            if handle == INVALID_SOCKET {
                return Err(WSAGetLastError());
            }
            let link = Self(handle, wsa);
            // Windows may retry a refused loopback SYN for two seconds.
            // The short identity probe needs that refusal before its deadline.
            // This applies only to our own socket to the local ADB server.
            let rto = TCP_INITIAL_RTO_PARAMETERS {
                Rtt: TCP_INITIAL_RTO_DEFAULT_RTT as _,
                MaxSynRetransmissions: TCP_INITIAL_RTO_NO_SYN_RETRANSMISSIONS as u8,
            };
            let mut ignored = 0;
            WSAIoctl(
                handle,
                SIO_TCP_INITIAL_RTO,
                (&rto as *const TCP_INITIAL_RTO_PARAMETERS).cast(),
                bytes::<TCP_INITIAL_RTO_PARAMETERS>(),
                null_mut(),
                0,
                &mut ignored,
                null_mut(),
                None,
            );
            let mut one = 1u32;
            if ioctlsocket(handle, FIONBIO, &mut one) != 0 {
                return Err(WSAGetLastError());
            }
            setsockopt(
                handle,
                IPPROTO_TCP,
                TCP_NODELAY,
                (&one as *const u32).cast(),
                4,
            );
            let local = SOCKADDR_IN {
                sin_family: AF_INET,
                sin_port: port.to_be(),
                sin_addr: addr(Ipv4Addr::LOCALHOST),
                sin_zero: [0; 8],
            };
            if connect(
                handle,
                (&local as *const SOCKADDR_IN).cast(),
                bytes::<SOCKADDR_IN>() as _,
            ) != 0
            {
                let code = WSAGetLastError();
                if code != WSAEWOULDBLOCK {
                    return Err(code);
                }
                // A failed connect may be reported as POLLERR with POLLWRNORM.
                let events = link.ready(POLLWRNORM, stop).ok_or(WSAETIMEDOUT)?;
                let mut status = 0i32;
                let mut size = 4;
                if getsockopt(
                    handle,
                    SOL_SOCKET,
                    SO_ERROR,
                    (&mut status as *mut i32).cast(),
                    &mut size,
                ) != 0
                {
                    return Err(WSAGetLastError());
                }
                if status != 0 {
                    return Err(status);
                }
                if events & POLLWRNORM == 0 || events & (POLLERR | POLLHUP | POLLNVAL) != 0 {
                    return Err(WSAECONNABORTED);
                }
            }
            Ok(link)
        }
    }
    // Poll only when a nonblocking operation would otherwise wait. The
    // caller supplies one deadline for the entire operation, not per byte.
    fn ready(&self, events: i16, stop: &Stop) -> Option<i16> {
        let mut p = WSAPOLLFD {
            fd: self.0,
            events,
            revents: 0,
        };
        while !stop.stopped() {
            let n = unsafe { WSAPoll(&mut p, 1, stop.left(POLL_MS) as i32) };
            if n < 0 {
                return None;
            }
            if n > 0 {
                return Some(p.revents);
            }
        }
        None
    }
    fn write(&self, mut src: &[u8], stop: &Stop) -> Option<()> {
        while !src.is_empty() {
            if stop.stopped() {
                return None;
            }
            let n = unsafe { send(self.0, src.as_ptr(), src.len() as _, 0) };
            if n > 0 {
                src = &src[n as usize..]
            } else if n < 0 && unsafe { WSAGetLastError() } == WSAEWOULDBLOCK {
                if self.ready(POLLWRNORM, stop)? & POLLWRNORM == 0 {
                    return None;
                }
            } else {
                return None;
            }
        }
        Some(())
    }
    fn read(&self, dst: &mut [u8], stop: &Stop) -> Option<usize> {
        while !stop.stopped() {
            let n = unsafe { recv(self.0, dst.as_mut_ptr(), dst.len() as _, 0) };
            if n >= 0 {
                return Some(n as usize);
            }
            if unsafe { WSAGetLastError() } != WSAEWOULDBLOCK {
                return None;
            }
            // A final data fragment can arrive together with FIN.
            if self.ready(POLLRDNORM, stop)? & (POLLRDNORM | POLLHUP) == 0 {
                return None;
            }
        }
        None
    }
    fn exact(&self, mut dst: &mut [u8], stop: &Stop) -> Option<()> {
        while !dst.is_empty() {
            let n = self.read(dst, stop)?;
            if n == 0 {
                return None;
            }
            dst = &mut dst[n..];
        }
        Some(())
    }
    fn request(&self, service: &str, stop: &Stop) -> Option<()> {
        if service.is_empty() || service.len() > 0xffff || service.contains('\0') {
            return None;
        }
        let msg = format!("{:04x}{service}", service.len());
        self.write(msg.as_bytes(), stop)?;
        let mut ack = [0; 4];
        self.exact(&mut ack, stop)?;
        // Drop the socket for FAIL, unknown statuses or truncated frames.
        // Server error text is never treated as output from the speaker.
        (ack == *b"OKAY").then_some(())
    }
    fn length_reply(&self, stop: &Stop) -> Option<Vec<u8>> {
        let mut head = [0; 4];
        self.exact(&mut head, stop)?;
        if !head.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let n = usize::from_str_radix(core::str::from_utf8(&head).ok()?, 16).ok()?;
        if n > 4096 {
            return None;
        }
        let mut body = vec![0; n];
        self.exact(&mut body, stop)?;
        Some(body)
    }
    fn read_out(&self, stop: &Stop) -> Option<Vec<u8>> {
        let mut result = Vec::new();
        let mut buf = [0; 1024];
        loop {
            let n = self.read(&mut buf, stop)?;
            if n == 0 {
                return Some(result);
            }
            if result.len() + n > MAX_REPLY {
                return None;
            }
            result.extend_from_slice(&buf[..n]);
        }
    }
    fn expect(&self, expected: &[u8], stop: &Stop) -> bool {
        let mut bytes = [0u8; 64];
        let mut pos = 0;
        let mut blanks = 0;
        while pos < bytes.len() {
            let Some(n) = self.read(&mut bytes[pos..], stop) else {
                return false;
            };
            if n == 0 {
                return false;
            }
            let next = pos + n;
            for i in pos..next {
                if bytes[i] != b'\n' {
                    continue;
                }
                let line = bytes[..i].trim_ascii();
                if line.is_empty() && blanks < 3 {
                    blanks += 1;
                    continue;
                }
                // Only one request may be in flight. Reject extra queued
                // responses rather than crediting a future heartbeat.
                return line == expected && i + 1 == next;
            }
            pos = next;
        }
        false
    }
}

fn target_ok(serial: &str) -> bool {
    serial
        .strip_suffix(":5555")
        .and_then(|s| s.parse::<Ipv4Addr>().ok())
        .is_some_and(|a| a.is_private())
}

// Only a refused loopback connection is eligible for a one-shot launch.
// Never restart an existing server or replay a partially executed command.
fn boot_server(stop: &Stop) -> bool {
    if stop.stopped() {
        return false;
    }
    if STARTING
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        while STARTING.load(Ordering::Acquire) {
            if !stop.sleep(25) {
                return false;
            }
        }
        return !stop.stopped();
    }
    let ok = super::adb_path()
        .and_then(|path| {
            Child::request(
                &path,
                &["-L", "tcp:localhost:5037", "start-server"],
                &stop.shorter(3800),
            )
        })
        .is_some();
    STARTING.store(false, Ordering::Release);
    ok
}

pub(super) struct Client {
    port: u16,
    #[cfg(all(test, has_fixture))]
    fixture: Option<&'static str>,
}
#[derive(Copy, Clone)]
pub(super) enum Operation {
    Connect,
    State,
    Disconnect,
}
impl Client {
    pub(super) fn local() -> Self {
        Self {
            port: PORT,
            #[cfg(all(test, has_fixture))]
            fixture: None,
        }
    }
    #[cfg(all(test, has_fixture))]
    pub(super) fn fixture() -> Self {
        Self {
            port: 0,
            fixture: Some(concat!(env!("OUT_DIR"), "\\fixture adb.exe")),
        }
    }
    fn open(&self, stop: &Stop) -> Option<Wire> {
        Wire::dial(self.port, &stop.shorter(600)).ok()
    }
    // Start the server only when acquiring a new station session, outside
    // the 650 ms identity probe. A release or a stale pulse must not start it.
    pub(super) fn ready(&self, stop: &Stop) -> bool {
        let limit = stop.shorter(4600);
        let Some(w) = self.open_with(&limit, || self.port == PORT && boot_server(&limit)) else {
            return false;
        };
        let reply = limit.shorter(650);
        w.request("host:version", &reply).is_some()
            && w.length_reply(&reply)
                .is_some_and(|v| v.len() == 4 && v.iter().all(u8::is_ascii_hexdigit))
    }
    fn open_with(&self, stop: &Stop, bootstrap: impl FnOnce() -> bool) -> Option<Wire> {
        let attempt = || Wire::dial(self.port, &stop.shorter(600));
        if stop.stopped() {
            return None;
        }
        let first = attempt();
        if matches!(first, Err(WSAECONNREFUSED)) && !stop.stopped() && bootstrap() {
            attempt().ok()
        } else {
            first.ok()
        }
    }
    pub(super) fn host(&self, op: Operation, serial: &str, stop: &Stop) -> Option<Vec<u8>> {
        use Operation::*;
        #[cfg(all(test, has_fixture))]
        if let Some(exe) = self.fixture {
            return match op {
                Connect => None,
                State => Child::request(exe, &["-s", serial, "get-state"], stop),
                Disconnect => Child::request(exe, &["disconnect", serial], stop),
            };
        }
        if !target_ok(serial) {
            return None;
        }
        let msg = match op {
            Connect => format!("host:connect:{serial}"),
            State => format!("host-serial:{serial}:get-state"),
            Disconnect => format!("host:disconnect:{serial}"),
        };
        let w = self.open(stop)?;
        w.request(&msg, stop)?;
        w.length_reply(stop)
    }
    // The paired Mini runs the original shell service (no shell_v2).
    // The server receives the device selector first, then the command
    // verbatim. Raw shell output follows the second OKAY without a length.
    fn shell_wire(&self, serial: &str, cmd: &str, stop: &Stop) -> Option<Wire> {
        if !target_ok(serial) || cmd.is_empty() || cmd.len() > 4088 || cmd.contains('\0') {
            return None;
        }
        let w = self.open(stop)?;
        w.request(&format!("host:transport:{serial}"), stop)?;
        w.request(&format!("shell:{cmd}"), stop)?;
        Some(w)
    }
    pub(super) fn shell(&self, serial: &str, cmd: &str, stop: &Stop) -> Option<Vec<u8>> {
        #[cfg(all(test, has_fixture))]
        if let Some(exe) = self.fixture {
            return Child::request(exe, &["-s", serial, "shell", cmd], stop);
        }
        self.shell_wire(serial, cmd, stop)?.read_out(stop)
    }
    pub(super) fn stream(&self, serial: &str, cmd: &str, stop: &Stop) -> Option<Pulse> {
        #[cfg(all(test, has_fixture))]
        if let Some(exe) = self.fixture {
            let mut child = Child::open(exe, &["-s", serial, "shell", cmd], true)?;
            return child
                .expect(b"OPEN", stop)
                .then_some(Pulse(Backend::Fixture(child)));
        }
        let w = self.shell_wire(serial, cmd, stop)?;
        w.expect(b"OPEN", stop).then_some(Pulse(Backend::Local(w)))
    }
}

enum Backend {
    Local(Wire),
    #[cfg(all(test, has_fixture))]
    Fixture(Child),
}
pub(crate) struct Pulse(Backend);
impl Pulse {
    pub(crate) fn keep(&mut self, stop: &Stop) -> bool {
        if stop.stopped() {
            return false;
        }
        match &mut self.0 {
            Backend::Local(w) => w.write(b"KEEP\n", stop).is_some() && w.expect(b"HELD", stop),
            #[cfg(all(test, has_fixture))]
            Backend::Fixture(child) => child.keep() && child.expect(b"HELD", stop),
        }
    }
}
