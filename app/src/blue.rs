//! Bluetooth power, paired-profile connection and fallback. Only explicit
//! manual commands may invoke the local KS driver without a LAN connection.
use crate::{
    audio,
    os::{self, Handle, Stop, Task},
    radio,
    station::{self, Station},
};
use alloc::string::String;
use core::ptr::null_mut;
use windows_sys::Win32::{Devices::Bluetooth::*, Foundation::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Pair,
    Identity,
    Busy,
    Blocked,
    Power,
    Network,
    Timeout,
    Failed,
    Phones,
}
impl Problem {
    pub fn retry(self) -> bool {
        !matches!(self, Self::Busy | Self::Blocked | Self::Identity)
    }
    pub fn message(self) -> &'static str {
        match self {
            Self::Pair => "В Windows нет сохранённого стереовыхода этой Мини 2.",
            Self::Identity => "Не удалось подтвердить, что это ваша Мини 2.",
            Self::Busy => "Мини 2 занята другим Bluetooth-устройством. Отключите его и повторите.",
            Self::Blocked => "Проверьте сопряжение Мини 2 с этим ПК в параметрах Bluetooth.",
            Self::Power => "Проверьте Bluetooth на ПК и колонке и повторите подключение.",
            Self::Network => {
                "Мини 2 не отвечает. Для включения Bluetooth на колонке нужна домашняя сеть."
            }
            Self::Timeout => "Мини 2 долго не отвечает. Повторите подключение.",
            Self::Failed => "Не удалось выбрать Мини 2. Проверьте подключение Bluetooth.",
            Self::Phones => "Проверьте USB-приёмник Vault White.",
        }
    }
}
pub fn address() -> Option<u64> {
    unsafe {
        let search_params = BLUETOOTH_FIND_RADIO_PARAMS {
            dwSize: os::bytes::<BLUETOOTH_FIND_RADIO_PARAMS>(),
        };
        let mut raw = null_mut();
        let find = BluetoothFindFirstRadio(&search_params, &mut raw);
        if find.is_null() {
            return None;
        }
        let radio = Handle::from(raw);
        let mut other = null_mut();
        let found = BluetoothFindNextRadio(find, &mut other) != 0;
        let last = GetLastError();
        BluetoothFindRadioClose(find);
        if found {
            drop(Handle::from(other));
            return None;
        }
        let radio = radio?;
        if last != ERROR_NO_MORE_ITEMS || BluetoothIsConnectable(radio.0) == 0 {
            return None;
        }
        let mut info = BLUETOOTH_RADIO_INFO::default();
        info.dwSize = os::bytes::<BLUETOOTH_RADIO_INFO>();
        if BluetoothGetRadioInfo(radio.0, &mut info) != ERROR_SUCCESS {
            return None;
        }
        let n = info.address.Anonymous.ullLong;
        (n > 0 && n < 0xffffffffffff).then_some(n)
    }
}
pub fn peer(id: u64, sep: char) -> Option<String> {
    if id == 0 || id >= 0xffffffffffff || !matches!(sep, ':' | '_') {
        return None;
    }
    let mac = format!("{id:012X}");
    let mut p = String::with_capacity(17);
    for (i, c) in mac.chars().enumerate() {
        if i != 0 && i % 2 == 0 {
            p.push(sep)
        }
        p.push(c)
    }
    Some(p)
}
fn local_radio(stop: &Stop) -> Option<u64> {
    if stop.stopped() {
        return None;
    }
    if let Some(radio) = address() {
        return Some(radio);
    }
    radio::enable_bluetooth(stop)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Start,
    Connect,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Connected,
    Ready,
    Requested,
    Pending,
}
pub fn request(mac: &str, id: u64, action: Request) -> Option<String> {
    if !station::valid_mac(mac) {
        return None;
    }
    let peer = peer(id, '_')?;
    let op = if action == Request::Start {
        "start"
    } else {
        "connect"
    };
    Some(format!(
        "set -- {mac} {peer} {op}\n{}",
        include_str!("../radio/bluetooth.sh").replace('\r', "")
    ))
}
fn reply(data: &[u8]) -> Result<Reply, Problem> {
    match data.trim_ascii() {
        b"connected" => Ok(Reply::Connected),
        b"ready" => Ok(Reply::Ready),
        b"requested" => Ok(Reply::Requested),
        b"pending" => Ok(Reply::Pending),
        b"unpaired" | b"blocked" => Err(Problem::Blocked),
        b"busy" => Err(Problem::Busy),
        b"identity" => Err(Problem::Identity),
        b"power" | b"visibility" => Err(Problem::Power),
        _ => Err(Problem::Failed),
    }
}
pub trait Profile {
    fn command(&mut self, r: Request) -> Result<Reply, Problem>;
    fn wait(&mut self, ms: u32) -> bool;
    fn stopped(&self) -> bool;
}
pub fn profile(p: &mut impl Profile, started: impl FnOnce()) -> Result<(), Problem> {
    if p.stopped() {
        return Err(Problem::Timeout);
    }
    let state = p.command(Request::Start)?;
    started();
    let grace = match state {
        Reply::Requested => 3100,
        Reply::Connected => 800,
        _ => 450,
    };
    if p.wait(grace) {
        return Ok(());
    }
    for ms in [3900, 5600] {
        if p.stopped() {
            return Err(Problem::Timeout);
        }
        p.command(Request::Connect)?;
        if p.wait(ms) {
            return Ok(());
        }
    }
    Err(Problem::Timeout)
}
fn wait_for_output(stop: &Stop, ms: u32) -> bool {
    let since = os::clock();
    let end = stop.shorter(ms as u64);
    while !end.stopped() {
        if audio::connected() {
            return true;
        }
        end.sleep(if os::clock() - since < 1000 { 22 } else { 95 });
    }
    !stop.stopped() && audio::connected()
}
struct Link<'a> {
    station: Station,
    radio: u64,
    stop: &'a Stop,
}
impl Profile for Link<'_> {
    fn command(&mut self, r: Request) -> Result<Reply, Problem> {
        let body = request(&self.station.mac, self.radio, r).ok_or(Problem::Identity)?;
        let Some(bytes) = self.station.shell(&body, self.stop) else {
            return if self.stop.stopped() {
                Err(Problem::Timeout)
            } else {
                Ok(Reply::Pending)
            };
        };
        reply(&bytes)
    }
    fn wait(&mut self, ms: u32) -> bool {
        wait_for_output(self.stop, ms)
    }
    fn stopped(&self) -> bool {
        self.stop.stopped()
    }
}
#[derive(Default, Debug, Clone, Copy)]
pub struct Marks {
    pub verified: Option<u64>,
    pub profile: Option<u64>,
    pub link: station::LinkReport,
    pub radio_ready: bool,
}
pub fn ensure(stop: &Stop, automatic: bool, marks: &mut Marks) -> Result<(), Problem> {
    let _com = audio::Apartment::enter().ok_or(Problem::Failed)?;
    if stop.stopped() {
        return Err(Problem::Timeout);
    }
    if audio::connected() {
        return Ok(());
    }
    if !audio::paired() {
        return Err(Problem::Pair);
    }
    let deadline = stop.shorter(12000);
    let t = deadline.clone();
    let worker = Task::spawn(move || local_radio(&t)).ok_or(Problem::Power)?;
    let station = Station::find_traced(stop, &mut marks.link);
    if station.is_ok() {
        marks.verified = Some(os::clock())
    }
    let radio = worker
        .join(deadline.left(12000).saturating_add(150))
        .flatten()
        .ok_or(Problem::Power)?;
    marks.radio_ready = true;
    if stop.stopped() {
        return Err(Problem::Timeout);
    }
    if audio::connected() {
        return Ok(());
    }
    let station = match station {
        Ok(s) => s,
        Err(station::Failure::Identity) => return Err(Problem::Identity),
        Err(station::Failure::Unavailable) => {
            if !automatic
                && !stop.stopped()
                && audio::local_reconnect(false)
                && wait_for_output(stop, 6500)
            {
                return Ok(());
            }
            return Err(Problem::Network);
        }
    };
    if !audio::paired() {
        return Err(Problem::Pair);
    }
    profile(
        &mut Link {
            station,
            radio,
            stop,
        },
        || marks.profile = Some(os::clock()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;
    const HOST: u64 = 0x020000000001;
    const MAC: &str = "02:00:00:00:00:02";
    #[test]
    #[cfg(has_fixture)]
    fn multiline_bluetooth_protocol() {
        let limit = Stop::new(5000).unwrap();
        let mut link = Link {
            station: Station::fixture(),
            radio: HOST,
            stop: &limit,
        };
        assert_eq!(link.command(Request::Start), Ok(Reply::Requested));
        assert_eq!(link.command(Request::Connect), Ok(Reply::Connected));
        limit.cancel();
        assert_eq!(link.command(Request::Connect), Err(Problem::Timeout));
    }
    #[test]
    fn build_request() {
        assert_eq!(peer(HOST, ':').unwrap(), "02:00:00:00:00:01");
        assert!(request(MAC, HOST, Request::Start)
            .unwrap()
            .starts_with("set -- 02:00:00:00:00:02 02_00_00_00_00_01 start\n"));
        for bad in [
            "",
            "02:00:00:00:00:02\n",
            "02:00:00:00:00:0;",
            "02-00-00-00-00-02",
        ] {
            assert!(request(bad, HOST, Request::Connect).is_none())
        }
        for bad in [0, 0xffffffffffffff, 0xffffffffffff] {
            assert!(peer(bad, ':').is_none())
        }
        assert!(peer(HOST, ';').is_none());
    }
    struct Stub {
        out: Result<Reply, Problem>,
        on: usize,
        cancel: bool,
        log: Vec<Request>,
        ms: Vec<u32>,
    }
    impl Profile for Stub {
        fn command(&mut self, r: Request) -> Result<Reply, Problem> {
            self.log.push(r);
            self.out
        }
        fn wait(&mut self, ms: u32) -> bool {
            self.ms.push(ms);
            self.ms.len() == self.on
        }
        fn stopped(&self) -> bool {
            self.cancel
        }
    }
    fn mock(out: Result<Reply, Problem>, on: usize) -> Stub {
        Stub {
            out,
            on,
            cancel: false,
            log: vec![],
            ms: vec![],
        }
    }
    #[test]
    fn phone_and_wrong_pair() {
        for text in [b"busy".as_slice(), b"identity", b"unpaired", b"blocked"] {
            let mut stub = mock(reply(text), 1);
            let e = profile(&mut stub, || unreachable!()).unwrap_err();
            assert!(!e.retry());
            assert_eq!(stub.log, [Request::Start]);
            assert!(stub.ms.is_empty());
        }
    }
    #[test]
    fn fast_and_retry() {
        for (value, grace) in [
            (Reply::Connected, 800),
            (Reply::Requested, 3100),
            (Reply::Ready, 450),
            (Reply::Pending, 450),
        ] {
            for on in 1..=4 {
                let mut stub = mock(Ok(value), on);
                assert_eq!(profile(&mut stub, || {}).is_ok(), on <= 3);
                assert_eq!(stub.ms, [grace, 3900, 5600][..on.min(3)]);
                assert_eq!(
                    stub.log,
                    [Request::Start, Request::Connect, Request::Connect][..on.min(3)]
                );
            }
        }
        let mut stub = mock(Ok(Reply::Requested), 1);
        stub.cancel = true;
        assert!(profile(&mut stub, || unreachable!()).is_err());
        assert!(stub.log.is_empty())
    }
    #[test]
    #[ignore]
    fn read_only_windows_radio() {
        println!("enabled single Bluetooth radio={}", address().is_some())
    }
}
