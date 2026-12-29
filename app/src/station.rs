//! Local control only. A known IP and mDNS are hints. Both the station's
//! exact model and its configured MAC are checked before any control command.
#[path = "adb.rs"]
pub(crate) mod adb;
use crate::os::{self, bytes, Stop};
use adb::{Client, Operation};
use alloc::{string::String, vec::Vec};
use core::{
    net::Ipv4Addr,
    ptr::null_mut,
    sync::atomic::{AtomicU32, AtomicU64, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
    Networking::WinSock::*,
};

const IDENT: &str = "cat /sys/class/net/wlan0/address /proc/device-tree/model";
const Q: &[u8] = b"\0\0\0\0\0\x01\0\0\0\0\0\0\x09_yandexio\x04_tcp\x05local\0\0\x0c\0\x01";
const MDNS: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    Unavailable,
    Identity,
}
// A connection can survive in the host ADB server after sleep while its
// remote end no longer answers. Only a previously identified Mini is
// eligible for transport recovery, never a new address from discovery.
static LAST_VERIFIED: AtomicU32 = AtomicU32::new(0);
static NEXT_REPAIR: AtomicU64 = AtomicU64::new(0);
#[derive(Clone, Copy, Default, Debug)]
pub struct LinkReport {
    pub stalled: bool,
    pub refreshed: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Probe {
    Verified,
    Wrong,
    Missing,
    Stalled,
}
trait ControlLink {
    fn probe(&self, stop: &Stop, ms: u64) -> Probe;
    fn connect(&self, stop: &Stop);
    fn refresh(&self, stop: &Stop) -> bool;
}

fn handshake(
    link: &impl ControlLink,
    stop: &Stop,
    trusted: bool,
    report: &mut LinkReport,
) -> Result<(), Failure> {
    if stop.stopped() {
        return Err(Failure::Unavailable);
    }
    let mut reply = link.probe(stop, 650);
    let mut repaired_here = false;
    if reply == Probe::Stalled {
        report.stalled = true;
        if trusted && !stop.stopped() {
            // A short second identity read prevents resetting a merely slow
            // but healthy socket. Missing/changed devices never get reset.
            reply = link.probe(stop, 400);
            if reply == Probe::Stalled && stop.left(2200) >= 1800 && !stop.stopped() {
                repaired_here = link.refresh(stop);
                report.refreshed |= repaired_here;
            }
        }
    }
    for delay in [0, 130] {
        match reply {
            Probe::Verified => return Ok(()),
            Probe::Wrong => return Err(Failure::Identity),
            Probe::Stalled if !repaired_here => return Err(Failure::Unavailable),
            _ => {}
        }
        if !stop.sleep(delay) {
            return Err(Failure::Unavailable);
        }
        link.connect(stop);
        if stop.stopped() {
            return Err(Failure::Unavailable);
        }
        reply = link.probe(stop, 750);
        report.stalled |= reply == Probe::Stalled;
    }
    match reply {
        Probe::Verified => Ok(()),
        Probe::Wrong => Err(Failure::Identity),
        _ => Err(Failure::Unavailable),
    }
}
pub fn valid_mac(s: &str) -> bool {
    s.len() == 17
        && s.bytes().enumerate().all(|(i, c)| {
            if i % 3 == 2 {
                c == b':'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
pub fn matches(data: &[u8], mac: &str) -> bool {
    if !valid_mac(mac) {
        return false;
    }
    let Ok(s) = core::str::from_utf8(data) else {
        return false;
    };
    let Some((addr, model)) = s.split_once('\n') else {
        return false;
    };
    addr.trim_end_matches('\r').eq_ignore_ascii_case(mac)
        && model.trim_end_matches(['\r', '\n', '\0']) == "Yandex Station Mini 2"
}
#[derive(Copy, Clone)]
struct Nic {
    addr: Ipv4Addr,
    prefix: u8,
}
impl Nic {
    fn local(&self, other: Ipv4Addr) -> bool {
        self.prefix > 0
            && self.prefix <= 32
            && other.is_private()
            && other != self.addr
            && !other.is_multicast()
            && !other.is_loopback()
            && !other.is_unspecified()
            && !other.is_broadcast()
            && (self.addr.to_bits() ^ other.to_bits()).leading_zeros() >= u32::from(self.prefix)
    }
}
fn interfaces() -> Vec<Nic> {
    let mut result = Vec::new();
    let mut size = 16384;
    for _ in 0..3 {
        if size > 4 * 1024 * 1024 {
            break;
        }
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let mut a = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        unsafe {
            let rc = GetAdaptersAddresses(
                AF_INET as u32,
                GAA_FLAG_INCLUDE_GATEWAYS,
                null_mut(),
                a,
                &mut size,
            );
            if rc == ERROR_BUFFER_OVERFLOW {
                continue;
            }
            if rc != ERROR_SUCCESS {
                break;
            }
            while let Some(adapter) = a.as_ref() {
                a = adapter.Next;
                if adapter.OperStatus != IfOperStatusUp
                    || !matches!(adapter.IfType, IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211)
                    || adapter.FirstGatewayAddress.is_null()
                {
                    continue;
                }
                let mut u = adapter.FirstUnicastAddress;
                while let Some(entry) = u.as_ref() {
                    u = entry.Next;
                    if entry.Address.iSockaddrLength < bytes::<SOCKADDR_IN>() as i32
                        || entry.Address.lpSockaddr.is_null()
                    {
                        continue;
                    }
                    let sa = &*entry.Address.lpSockaddr.cast::<SOCKADDR_IN>();
                    if sa.sin_family != AF_INET {
                        continue;
                    }
                    let addr = Ipv4Addr::from(sa.sin_addr.S_un.S_addr.to_ne_bytes());
                    let nic = Nic {
                        addr,
                        prefix: entry.OnLinkPrefixLength,
                    };
                    if addr.is_private() && nic.prefix > 0 && nic.prefix < 32 {
                        result.push(nic)
                    }
                }
            }
        }
        break;
    }
    result
}
fn addr(ip: Ipv4Addr) -> IN_ADDR {
    IN_ADDR {
        S_un: IN_ADDR_0 {
            S_addr: u32::from_ne_bytes(ip.octets()),
        },
    }
}
fn target(ip: Ipv4Addr) -> SOCKADDR_IN {
    SOCKADDR_IN {
        sin_family: AF_INET,
        sin_port: 5353u16.to_be(),
        sin_addr: addr(ip),
        sin_zero: [0; 8],
    }
}
struct Datagram(SOCKET);
impl Drop for Datagram {
    fn drop(&mut self) {
        unsafe {
            closesocket(self.0);
        }
    }
}
struct Winsock;
impl Drop for Winsock {
    fn drop(&mut self) {
        unsafe {
            WSACleanup();
        }
    }
}
fn metadata(packet: &[u8], id: &str) -> bool {
    let key = format!("deviceId={id}");

    // DNS-SD TXT entries are length-prefixed octet strings. The next length
    // may look like an ASCII letter. A NUL-delimited reply is also accepted.
    [b"platform=yandexmini_2".as_slice(), key.as_bytes()]
        .iter()
        .all(|needle| {
            packet.windows(needle.len()).enumerate().any(|(i, x)| {
                x == *needle
                    && ((i > 0 && packet[i - 1] as usize == x.len())
                        || ((i == 0 || packet[i - 1] == 0)
                            && packet.get(i + x.len()).is_none_or(|c| *c == 0)))
            })
        })
}
fn discover(nic: Nic, id: &str, stop: &Stop) -> Option<Ipv4Addr> {
    unsafe {
        let mut wsa = WSADATA::default();
        if WSAStartup(0x202, &mut wsa) != 0 {
            return None;
        }
        let _w = Winsock;
        let s = socket(AF_INET as i32, SOCK_DGRAM, IPPROTO_UDP);
        if s == INVALID_SOCKET {
            return None;
        }
        let _socket = Datagram(s);
        fn opt<T>(s: SOCKET, level: i32, key: i32, x: &T) -> bool {
            unsafe { setsockopt(s, level, key, (x as *const T).cast(), bytes::<T>() as i32) == 0 }
        }
        let from = target(Ipv4Addr::UNSPECIFIED);
        let to = target(MDNS);
        let n = bytes::<SOCKADDR_IN>() as i32;
        let membership = IP_MREQ {
            imr_multiaddr: addr(MDNS),
            imr_interface: addr(nic.addr),
        };
        if !opt(s, SOL_SOCKET, SO_REUSEADDR, &1u32)
            || bind(s, (&from as *const SOCKADDR_IN).cast(), n) != 0
            || !opt(s, IPPROTO_IP, IP_ADD_MEMBERSHIP, &membership)
            || !opt(s, IPPROTO_IP, IP_MULTICAST_IF, &addr(nic.addr))
            || !opt(s, IPPROTO_IP, IP_MULTICAST_TTL, &1u32)
            || !opt(s, SOL_SOCKET, SO_RCVTIMEO, &85u32)
        {
            return None;
        }
        let mut buf = [0; 4096];
        for _ in 0..3 {
            if stop.stopped()
                || sendto(
                    s,
                    Q.as_ptr(),
                    Q.len() as i32,
                    0,
                    (&to as *const SOCKADDR_IN).cast(),
                    n,
                ) < 0
            {
                return None;
            }
            let window = stop.shorter(950);
            while !window.stopped() {
                let mut peer = SOCKADDR_IN::default();
                let mut plen = n;
                let read = recvfrom(
                    s,
                    buf.as_mut_ptr(),
                    buf.len() as i32,
                    0,
                    (&mut peer as *mut SOCKADDR_IN).cast(),
                    &mut plen,
                );
                if read < 0 {
                    if matches!(
                        WSAGetLastError(),
                        WSAETIMEDOUT | WSAEMSGSIZE | WSAEWOULDBLOCK
                    ) {
                        continue;
                    }
                    return None;
                }
                let ip = Ipv4Addr::from(peer.sin_addr.S_un.S_addr.to_ne_bytes());
                if nic.local(ip) && metadata(&buf[..read as usize], id) {
                    return Some(ip);
                }
            }
        }
    }
    None
}
pub struct Station {
    adb: Client,
    serial: String,
    pub mac: String,
}
impl ControlLink for Station {
    fn probe(&self, stop: &Stop, ms: u64) -> Probe {
        let limit = stop.shorter(ms);
        match self.shell(IDENT, &limit) {
            Some(b) if matches(&b, &self.mac) => Probe::Verified,
            Some(_) => Probe::Wrong,
            None if limit.stopped() && !stop.stopped() => Probe::Stalled,
            None => Probe::Missing,
        }
    }
    fn connect(&self, stop: &Stop) {
        self.adb
            .host(Operation::Connect, &self.serial, &stop.shorter(1250));
    }
    fn refresh(&self, stop: &Stop) -> bool {
        let trusted = LAST_VERIFIED.load(Ordering::Acquire);
        if trusted == 0 || self.serial != format!("{}:5555", Ipv4Addr::from_bits(trusted)) {
            return false;
        }
        let Some(state) = self
            .adb
            .host(Operation::State, &self.serial, &stop.shorter(500))
        else {
            return false;
        };
        if state.trim_ascii() != b"device" || stop.stopped() || stop.left(1500) < 1500 {
            return false;
        }
        let now = os::clock();
        let prior = NEXT_REPAIR.load(Ordering::Acquire);
        if prior > now
            || NEXT_REPAIR
                .compare_exchange(prior, now + 30000, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
        {
            return false;
        }
        // No kill-server, no unqualified disconnect. Do not change the
        // speaker's pairing or any other ADB transport. Reattach below,
        // then validate model AND MAC before any Bluetooth operation.
        self.adb
            .host(Operation::Disconnect, &self.serial, &stop.shorter(950))
            .is_some_and(|v| v.trim_ascii().starts_with(b"disconnected"))
    }
}
// Check only the local prerequisites. No ADB subprocess, discovery or socket.
fn adb_path() -> Option<String> {
    use crate::os::{env, exists, text, wide};
    use windows_sys::Win32::Storage::FileSystem::*;
    // Prefer the official per-user winget package. Ignore relative PATH entries.
    if let Some(local) = env("LOCALAPPDATA") {
        let root = format!(r"{}\Microsoft\WinGet\Packages", local);
        let mut entry = WIN32_FIND_DATAW::default();
        unsafe {
            let search = FindFirstFileW(
                wide(&format!(r"{}\Google.PlatformTools_*", root)).as_ptr(),
                &mut entry,
            );
            if search != INVALID_HANDLE_VALUE {
                let candidate = loop {
                    let exe = format!(
                        r"{}\{}\platform-tools\adb.exe",
                        root,
                        text(&entry.cFileName)
                    );
                    if exists(&exe) {
                        break Some(exe);
                    }
                    if FindNextFileW(search, &mut entry) == 0 {
                        break None;
                    }
                };
                FindClose(search);
                if candidate.is_some() {
                    return candidate;
                }
            }
        }
    }
    for d in env("PATH")?.split(';') {
        let dir = d.trim().trim_matches('"').trim_end_matches('\\');
        if dir.as_bytes().get(1..3) != Some(b":\\") {
            continue;
        }
        let exe = format!(r"{}\adb.exe", dir);
        if exists(&exe) {
            return Some(exe);
        }
    }
    None
}

pub fn configured() -> bool {
    crate::profile::owner().is_some() && adb_path().is_some()
}
impl Station {
    #[cfg(all(test, has_fixture))]
    pub fn fixture() -> Self {
        Self {
            adb: Client::fixture(),
            serial: "fixture-only".into(),
            mac: "02:00:00:00:00:02".into(),
        }
    }
    pub fn find(stop: &Stop) -> Result<Self, Failure> {
        Self::find_traced(stop, &mut LinkReport::default())
    }
    pub fn find_traced(stop: &Stop, report: &mut LinkReport) -> Result<Self, Failure> {
        use Failure::*;
        if stop.stopped() {
            return Err(Unavailable);
        }
        let target = crate::profile::owner().ok_or(Identity)?;
        let (id, mac) = (&target.station, target.mac.clone());
        let adb = Client::local();
        let nics = interfaces();
        if nics.is_empty() || !adb.ready(stop) {
            return Err(Unavailable);
        }
        let last = LAST_VERIFIED.load(Ordering::Acquire);
        let remembered = Ipv4Addr::from_bits(last);
        let preferred = if last != 0 && nics.iter().any(|a| a.local(remembered)) {
            remembered
        } else {
            target.address
        };
        let known = nics.iter().any(|a| a.local(preferred));
        let mut me = Self {
            adb,
            serial: format!("{preferred}:5555"),
            mac,
        };
        if known {
            let trusted = last == preferred.to_bits();
            let fast = stop.shorter(if trusted { 4700 } else { 1350 });
            if handshake(&me, &fast, trusted, report).is_ok() {
                LAST_VERIFIED.store(preferred.to_bits(), Ordering::Release);
                return Ok(me);
            }
        }
        if stop.stopped() {
            return Err(Unavailable);
        }
        let ip = match nics.into_iter().find_map(|n| discover(n, id, stop)) {
            Some(ip) => ip,
            None if known => preferred,
            None => return Err(Unavailable),
        };
        me.serial = format!("{ip}:5555");
        me.connect(stop);
        match me.probe(stop, 1350) {
            Probe::Verified => {}
            Probe::Wrong => return Err(Identity),
            Probe::Stalled => {
                report.stalled = true;
                return Err(Unavailable);
            }
            Probe::Missing => return Err(Unavailable),
        }
        LAST_VERIFIED.store(ip.to_bits(), Ordering::Release);
        Ok(me)
    }
    pub fn shell(&self, cmd: &str, stop: &Stop) -> Option<Vec<u8>> {
        self.adb.shell(&self.serial, cmd, &stop.shorter(6500))
    }
    pub fn stream(&self, cmd: &str, stop: &Stop) -> Option<adb::Pulse> {
        self.adb.stream(&self.serial, cmd, stop)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;
    struct Scripted<'a> {
        replies: &'a [Probe],
        reads: Cell<usize>,
        connects: Cell<usize>,
        resets: Cell<usize>,
        can_reset: bool,
    }
    impl<'a> Scripted<'a> {
        fn new(replies: &'a [Probe]) -> Self {
            Self {
                replies,
                reads: Cell::new(0),
                connects: Cell::new(0),
                resets: Cell::new(0),
                can_reset: true,
            }
        }
        fn counts(&self) -> (usize, usize, usize) {
            (self.reads.get(), self.connects.get(), self.resets.get())
        }
    }
    impl ControlLink for Scripted<'_> {
        fn probe(&self, _: &Stop, _: u64) -> Probe {
            let i = self.reads.get();
            self.reads.set(i + 1);
            self.replies[i]
        }
        fn connect(&self, _: &Stop) {
            self.connects.set(self.connects.get() + 1);
        }
        fn refresh(&self, _: &Stop) -> bool {
            self.resets.set(self.resets.get() + 1);
            self.can_reset
        }
    }
    #[test]
    fn resume_normal_slow_and_missing_do_not_reset() {
        use Probe::*;
        let stop = Stop::new(5000).unwrap();
        for (answers, counts) in [
            (&[Verified][..], (1, 0, 0)),
            (&[Stalled, Verified][..], (2, 0, 0)),
            (&[Missing, Verified][..], (2, 1, 0)),
            (&[Stalled, Missing, Verified][..], (3, 1, 0)),
        ] {
            let a = Scripted::new(answers);
            let mut report = LinkReport::default();
            assert_eq!(handshake(&a, &stop, true, &mut report), Ok(()));
            assert_eq!(a.counts(), counts);
            assert_eq!(report.stalled, answers[0] == Stalled);
            assert!(!report.refreshed);
        }
    }
    #[test]
    fn resume_requires_new_identity_after_scoped_reconnect() {
        use Probe::*;
        let stop = Stop::new(5000).unwrap();
        for result in [Verified, Wrong] {
            let replies = [Stalled, Stalled, result];
            let a = Scripted::new(&replies);
            let mut report = LinkReport::default();
            assert_eq!(
                handshake(&a, &stop, true, &mut report),
                if result == Verified {
                    Ok(())
                } else {
                    Err(Failure::Identity)
                }
            );
            assert_eq!(a.counts(), (3, 1, 1));
            assert!(report.stalled && report.refreshed);
        }
    }
    #[test]
    fn resume_rejects_untrusted_wrong_expired_and_cancelled() {
        use Probe::*;
        let stop = Stop::new(5000).unwrap();
        let mut report = LinkReport {
            stalled: true,
            refreshed: true,
        };
        let a = Scripted::new(&[Stalled]);
        assert_eq!(
            handshake(&a, &stop, false, &mut report),
            Err(Failure::Unavailable)
        );
        assert_eq!(a.counts(), (1, 0, 0));
        let a = Scripted::new(&[Stalled, Wrong]);
        assert_eq!(
            handshake(&a, &stop, true, &mut report),
            Err(Failure::Identity)
        );
        assert_eq!(a.counts(), (2, 0, 0));
        let a = Scripted::new(&[Stalled, Stalled]);
        assert_eq!(
            handshake(&a, &stop.shorter(1400), true, &mut report),
            Err(Failure::Unavailable)
        );
        assert_eq!(a.counts(), (2, 0, 0));
        let mut a = Scripted::new(&[Stalled, Stalled]);
        a.can_reset = false;
        assert_eq!(
            handshake(&a, &stop, true, &mut report),
            Err(Failure::Unavailable)
        );
        assert_eq!(a.counts(), (2, 0, 1));
        stop.cancel();
        let a = Scripted::new(&[]);
        assert_eq!(
            handshake(&a, &stop, true, &mut report),
            Err(Failure::Unavailable)
        );
        assert_eq!(a.counts(), (0, 0, 0));
    }
    #[cfg(has_fixture)]
    #[test]
    fn resume_only_the_verified_transport_and_only_once() {
        let stop = Stop::new(5000).unwrap();
        let mut a = Station::fixture();
        let old = LAST_VERIFIED.swap(0, Ordering::AcqRel);
        let cooldown = NEXT_REPAIR.swap(0, Ordering::AcqRel);
        a.serial = "192.0.2.77:5555".into();
        assert!(!a.refresh(&stop));
        LAST_VERIFIED.store(Ipv4Addr::new(192, 0, 2, 77).to_bits(), Ordering::Release);
        a.serial = "192.0.2.78:5555".into();
        assert!(!a.refresh(&stop));
        a.serial = "192.0.2.77:5555".into();
        assert!(a.refresh(&stop));
        assert!(!a.refresh(&stop));
        LAST_VERIFIED.store(old, Ordering::Release);
        NEXT_REPAIR.store(cooldown, Ordering::Release);
    }
    #[test]
    fn identity() {
        let m = "aa:bb:cc:00:00:02";
        assert!(matches(
            b"AA:BB:CC:00:00:02\r\r\nYandex Station Mini 2\0",
            &m
        ));
        assert!(!matches(
            b"aa:bb:cc:00:00:02\nYandex Station Mini 2 Max\0",
            &m
        ));
        assert!(!matches(b"aa:bb:cc:00:00:03\nYandex Station Mini 2\0", &m));
    }
    #[test]
    fn addresses() {
        let n = Nic {
            addr: Ipv4Addr::new(192, 168, 1, 11),
            prefix: 24,
        };
        assert!(n.local(Ipv4Addr::new(192, 168, 1, 12)));
        assert!(!n.local(n.addr));
        assert!(!n.local(Ipv4Addr::new(192, 168, 2, 9)));
        assert!(!n.local(Ipv4Addr::LOCALHOST));
        let wide = Nic {
            addr: Ipv4Addr::new(10, 0, 0, 1),
            prefix: 4,
        };
        assert!(!wide.local(Ipv4Addr::new(8, 8, 8, 8)));
        assert_eq!(Q.len(), 38);
        let pkt = b"platform=yandexmini_2\0deviceId=ABCD\0";
        assert!(metadata(pkt, "ABCD"));
        assert!(!metadata(pkt, "ABC"));
        let pkt = b"\x15platform=yandexmini_2\x0ddeviceId=ABCD\x41more";
        assert!(metadata(pkt, "ABCD"));
        assert!(!metadata(pkt, "ABC"));
        assert!(!metadata(
            b"platform=yandexmini_2\0otherdeviceId=ABCD",
            "ABCD"
        ));
        assert!(!metadata(
            b"platform=yandexmini_2_max\0deviceId=ABCD",
            "ABCD"
        ));
    }
    #[cfg(has_fixture)]
    #[test]
    fn simulated_shell_boundaries() {
        let f = Station::fixture();
        let s = Stop::new(5000).unwrap();
        assert!(matches(&f.shell(IDENT, &s).unwrap(), &f.mac));
        assert!(f.shell("fixture:unknown", &s).is_none());
        assert!(f.shell("fixture:large", &s).is_none());
        let t = os::clock();
        assert!(f.shell("fixture:hang", &s.shorter(160)).is_none());
        assert!(os::clock() - t < 2200);
        assert!(!s.stopped());
    }
    #[test]
    #[ignore]
    fn read_only_windows_station_config() {
        let target = crate::profile::owner().unwrap();
        println!(
            "matching LAN present={}, adb={}",
            interfaces().iter().any(|a| a.local(target.address)),
            adb_path().is_some()
        );
    }
}
