//! Single-use, exclusive IPv4 loopback listener. There is no discovery or
//! external endpoint. In the system build only the kernel importer is admitted.
use crate::{
    contract::Ticket,
    os::{self, Handle},
    Result,
};
use alloc::vec::Vec;
use core::ptr::null;
use windows_sys::Win32::{Foundation::HANDLE, Networking::WinSock::*};

pub struct Network;
impl Network {
    pub fn start() -> Result<Self> {
        let mut w = WSADATA::default();
        if unsafe { WSAStartup(0x202, &mut w) } != 0 {
            return Err("Winsock startup");
        }
        Ok(Self)
    }
}
impl Drop for Network {
    fn drop(&mut self) {
        unsafe { WSACleanup() };
    }
}
pub struct Socket(SOCKET);
impl Drop for Socket {
    fn drop(&mut self) {
        unsafe { closesocket(self.0) };
    }
}
fn local(port: u16) -> SOCKADDR_IN {
    let mut a = SOCKADDR_IN {
        sin_family: AF_INET,
        sin_port: port.to_be(),
        ..Default::default()
    };
    a.sin_addr.S_un.S_addr = u32::from_ne_bytes([127, 0, 0, 1]);
    a
}
fn good(addr: &SOCKADDR_IN) -> bool {
    addr.sin_family == AF_INET
        && addr.sin_port != 0
        && unsafe { addr.sin_addr.S_un.S_addr.to_ne_bytes() } == [127, 0, 0, 1]
}
fn check(n: i32, e: &'static str) -> Result<()> {
    if n == SOCKET_ERROR {
        Err(e)
    } else {
        Ok(())
    }
}
impl Socket {
    fn open() -> Result<Self> {
        let raw = unsafe {
            WSASocketW(
                AF_INET as i32,
                SOCK_STREAM,
                IPPROTO_TCP,
                null(),
                0,
                WSA_FLAG_NO_HANDLE_INHERIT | WSA_FLAG_OVERLAPPED,
            )
        };
        if raw == INVALID_SOCKET {
            Err("socket creation")
        } else {
            Ok(Self(raw))
        }
    }
    fn option(&self, level: i32, key: i32, v: u32) -> Result<()> {
        check(
            unsafe { setsockopt(self.0, level, key, (&raw const v).cast(), 4) },
            "socket option",
        )
    }
    pub fn listen() -> Result<(Self, u16)> {
        let s = Self::open()?;
        s.option(SOL_SOCKET, SO_EXCLUSIVEADDRUSE, 1)?;
        let mut a = local(0);
        let mut n = size_of::<SOCKADDR_IN>() as i32;
        check(
            unsafe { bind(s.0, (&raw const a).cast(), n) },
            "bind loopback",
        )?;
        check(
            unsafe { getsockname(s.0, (&raw mut a).cast(), &mut n) },
            "local port",
        )?;
        if !good(&a) || n != size_of::<SOCKADDR_IN>() as i32 {
            return Err("unexpected listener");
        }
        check(unsafe { listen(s.0, 4) }, "listen")?;
        Ok((s, u16::from_be(a.sin_port)))
    }
    #[cfg(feature = "bench")]
    pub fn connect(port: u16) -> Result<Self> {
        let s = Self::open()?;
        let a = local(port);
        check(
            unsafe { connect(s.0, (&raw const a).cast(), size_of_val(&a) as i32) },
            "connect loopback",
        )?;
        s.option(IPPROTO_TCP, TCP_NODELAY, 1)?;
        s.nonblocking()?;
        Ok(s)
    }
    fn nonblocking(&self) -> Result<()> {
        let mut flag = 1;
        check(
            unsafe { ioctlsocket(self.0, FIONBIO, &mut flag) },
            "nonblocking",
        )
    }
    fn poll(&self, events: i16, ms: i32) -> Result<bool> {
        let mut f = WSAPOLLFD {
            fd: self.0,
            events,
            revents: 0,
        };
        let n = unsafe { WSAPoll(&mut f, 1, ms) };
        check(n, "socket poll")?;
        if f.revents & events != 0 {
            return Ok(true);
        }
        if f.revents != 0 {
            return Err("closed endpoint");
        }
        Ok(false)
    }
    pub fn recv(&self, buf: &mut [u8]) -> Result<Option<usize>> {
        let n = unsafe { recv(self.0, buf.as_mut_ptr(), buf.len() as i32, 0) };
        if n > 0 {
            return Ok(Some(n as usize));
        }
        if n == SOCKET_ERROR && unsafe { WSAGetLastError() } == WSAEWOULDBLOCK {
            return Ok(None);
        }
        Err("controller disconnected")
    }
    #[cfg(feature = "bench")]
    pub fn sample_read(&self, b: &mut [u8], deadline: u64) -> Result<usize> {
        if b.is_empty() {
            return Err("batch capacity");
        }
        while os::tick() < deadline {
            if let Some(n) = self.recv(b)? {
                return Ok(n);
            }
            self.poll(POLLRDNORM, 30)?;
        }
        Err("batch timed out")
    }
    pub fn read_exact(&self, mut b: &mut [u8], deadline: u64) -> Result<()> {
        while !b.is_empty() {
            if os::tick() >= deadline {
                return Err("read timeout");
            }
            if let Some(n) = self.recv(b)? {
                b = &mut b[n..]
            } else {
                self.poll(POLLRDNORM, 30)?;
            }
        }
        Ok(())
    }
    pub fn write(&self, mut b: &[u8]) -> Result<()> {
        let until = os::tick() + 600;
        while !b.is_empty() {
            if os::tick() >= until {
                return Err("controller stalled");
            }
            let n = unsafe { send(self.0, b.as_ptr(), b.len() as i32, 0) };
            if n > 0 {
                b = &b[n as usize..];
                continue;
            }
            if n != SOCKET_ERROR || unsafe { WSAGetLastError() } != WSAEWOULDBLOCK {
                return Err("controller write");
            }
            self.poll(POLLWRNORM, 25)?;
        }
        Ok(())
    }
    pub fn batch(&self, frames: &[Vec<u8>]) -> Result<()> {
        if frames.len() == 1 {
            return self.write(&frames[0]);
        }
        let total = frames.iter().map(Vec::len).sum::<usize>();
        let mut v = Vec::with_capacity(total.min(65536));
        for frame in frames {
            if v.len() + frame.len() > 65536 && !v.is_empty() {
                self.write(&v)?;
                v.clear();
            }
            v.extend_from_slice(frame);
        }
        self.write(&v)
    }
    pub fn admit(self, t: &Ticket, stop: &Handle) -> Result<(Self, [u8; 40])> {
        let until = os::tick() + 7000;
        while os::tick() < until && !stop.signaled()? {
            if !self.poll(POLLRDNORM, 60)? {
                continue;
            }
            let mut a = SOCKADDR_IN::default();
            let mut len = size_of_val(&a) as i32;
            let raw = unsafe { accept(self.0, (&raw mut a).cast(), &mut len) };
            if raw == INVALID_SOCKET {
                return Err("import accept");
            }
            let peer = Socket(raw);
            if len != size_of_val(&a) as i32 || !good(&a) {
                continue;
            }
            #[cfg(feature = "windows-service")]
            if !crate::system::kernel_peer(u16::from_be(a.sin_port), t.port) {
                continue;
            }
            peer.nonblocking()?;
            peer.option(IPPROTO_TCP, TCP_NODELAY, 1)?;
            let mut preamble = [0; 40];
            if peer
                .read_exact(&mut preamble, until.min(os::tick() + 500))
                .is_err()
                || preamble[..8] != [1, 17, 128, 3, 0, 0, 0, 0]
                || &preamble[8..39] != t.bus.as_bytes()
                || preamble[39] != 0
            {
                continue;
            }
            return Ok((peer, preamble));
        }
        Err("no authorised importer")
    }
    pub fn arm(&self, event: HANDLE) -> Result<()> {
        check(
            unsafe { WSAEventSelect(self.0, event as isize, (FD_READ | FD_CLOSE) as i32) },
            "network wait",
        )
    }
    pub fn acknowledge(&self, event: HANDLE) -> Result<()> {
        let mut e = WSANETWORKEVENTS::default();
        check(
            unsafe { WSAEnumNetworkEvents(self.0, event as isize, &mut e) },
            "network events",
        )?;
        if e.iErrorCode.iter().any(|v| *v != 0) || e.lNetworkEvents & FD_CLOSE as i32 != 0 {
            return Err("dead controller");
        }
        Ok(())
    }
}
