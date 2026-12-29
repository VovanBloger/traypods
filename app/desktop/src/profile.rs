//! Local data for exactly one Mini 2. No scripts, command lines or paths.
//! The identity is immutable for the process lifetime, including worker threads.
use crate::{os, prefs::Settings, station};
use alloc::{boxed::Box, string::String};
use core::{
    net::Ipv4Addr,
    ptr::null_mut,
    sync::atomic::{AtomicPtr, Ordering},
};
use windows_sys::Win32::Storage::FileSystem::*;

const FILE: &str = "Mini2.ini";
const LIMIT: usize = 1536;
#[derive(Clone, PartialEq, Eq)]
pub struct Owner {
    pub mini: String,
    pub headset: Option<String>,
    pub station: String,
    pub mac: String,
    pub address: Ipv4Addr,
}
#[derive(Clone, PartialEq, Eq)]
struct Profile {
    owner: Owner,
    login: bool,
    short: bool,
}

fn bit(text: &str) -> Option<bool> {
    match text {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}
fn endpoint(s: &str) -> Option<String> {
    if !s.starts_with("{0.0.0.00000000}.{")
        || !crate::prefs::valid(s)
        || s.ends_with("{00000000-0000-0000-0000-000000000000}")
    {
        return None;
    }
    Some(s.into())
}
fn parse(doc: &str) -> Option<Profile> {
    if doc.len() > LIMIT {
        return None;
    }
    let (mut mini, mut headset, mut station_id, mut mac, mut address, mut login, mut short) =
        (None, None, None, None, None, None, None);
    let mut rows = doc.strip_prefix('\u{feff}').unwrap_or(doc).lines();
    if rows.next()?.trim() != "[Mini2.v1]" {
        return None;
    }
    for row in rows {
        let row = row.trim();
        if row.is_empty() {
            continue;
        }
        let (k, v) = row.split_once('=')?;
        let v = v.trim();
        match k.trim() {
            "audio_output" if mini.is_none() => mini = Some(endpoint(v)?),
            "headphone_output" if headset.is_none() => headset = Some(endpoint(v)?),
            "device_id"
                if station_id.is_none()
                    && !v.is_empty()
                    && v.len() <= 64
                    && v.bytes().all(|b| b.is_ascii_alphanumeric()) =>
            {
                station_id = Some(String::from(v))
            }
            "wifi_mac"
                if mac.is_none()
                    && station::valid_mac(v)
                    && v != "00:00:00:00:00:00"
                    && u8::from_str_radix(&v[..2], 16).ok()? & 1 == 0 =>
            {
                mac = Some(v.to_ascii_lowercase())
            }
            "lan_hint" if address.is_none() => {
                let ip = v.parse::<Ipv4Addr>().ok()?;
                if !ip.is_private() {
                    return None;
                }
                address = Some(ip);
            }
            "connect_on_login_and_resume" if login.is_none() => login = Some(bit(v)?),
            "low_latency" if short.is_none() => short = Some(bit(v)?),
            _ => return None,
        }
    }
    let owner = Owner {
        mini: mini?,
        headset,
        station: station_id?,
        mac: mac?,
        address: address?,
    };
    if owner
        .headset
        .as_deref()
        .is_some_and(|id| owner.mini.eq_ignore_ascii_case(id))
    {
        return None;
    }
    Some(Profile {
        owner,
        login: login?,
        short: short?,
    })
}

impl Profile {
    fn encode(&self) -> String {
        let p = &self.owner;
        let mut text = format!(
            "[Mini2.v1]\nconnect_on_login_and_resume={}\nlow_latency={}\naudio_output={}\n",
            self.login as u8, self.short as u8, p.mini
        );
        // Existing profiles may include an explicit fallback receiver.
        if let Some(id) = &p.headset {
            text.push_str("headphone_output=");
            text.push_str(id);
            text.push('\n');
        }
        text.push_str(&format!(
            "device_id={}\nwifi_mac={}\nlan_hint={}\n",
            p.station, p.mac, p.address
        ));
        text
    }
    fn read() -> Option<Self> {
        let path = os::app_path(FILE)?;
        if path.starts_with(r"\\") {
            return None;
        }
        let a = unsafe { GetFileAttributesW(os::wide(&path).as_ptr()) };
        if a == INVALID_FILE_ATTRIBUTES
            || a & (FILE_ATTRIBUTE_REPARSE_POINT
                | FILE_ATTRIBUTE_DIRECTORY
                | FILE_ATTRIBUTE_OFFLINE)
                != 0
        {
            return None;
        }
        let bytes = os::read_prefix(&path, LIMIT + 1)?;
        parse(core::str::from_utf8(&bytes).ok()?)
    }
}
#[cfg(test)]
const FIXTURE:&str="[Mini2.v1]\nconnect_on_login_and_resume=1\nlow_latency=1\naudio_output={0.0.0.00000000}.{01234567-0000-0001-0002-123456789001}\nheadphone_output={0.0.0.00000000}.{12345678-0001-0002-0003-123456789002}\ndevice_id=TEST123\nwifi_mac=02:00:00:00:00:02\nlan_hint=192.168.55.2\n";

fn cached() -> Option<&'static Profile> {
    // One allocation is retained until process exit. Only the winning thread
    // publishes its fully initialized box. No writes occur after publication.
    static SLOT: AtomicPtr<Option<Profile>> = AtomicPtr::new(null_mut());
    let mut ptr = SLOT.load(Ordering::Acquire);
    if ptr.is_null() {
        let loaded = Profile::read();
        #[cfg(test)]
        let loaded = loaded.or_else(|| parse(FIXTURE));
        let made = Box::into_raw(Box::new(loaded));
        ptr = match SLOT.compare_exchange(null_mut(), made, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => made,
            Err(p) => {
                unsafe { drop(Box::from_raw(made)) }
                p
            }
        };
    }
    unsafe { (&*ptr).as_ref() }
}
pub fn owner() -> Option<&'static Owner> {
    cached().map(|p| &p.owner)
}
pub fn mini_id() -> &'static str {
    owner().map_or("<unconfigured-mini>", |p| p.mini.as_str())
}
pub fn vault_id() -> &'static str {
    owner()
        .and_then(|p| p.headset.as_deref())
        .unwrap_or("<unconfigured-usb>")
}

pub fn apply(settings: &mut Settings) {
    let cfg = cached();
    #[cfg(test)]
    let from_disk = Profile::read();
    #[cfg(test)]
    let cfg = from_disk.as_ref().or(cfg);
    settings.mini_start = cfg.is_some_and(|p| p.login);
    settings.mini_buffer = cfg.is_some_and(|p| p.short);
}
fn changed(old: &Settings, next: &Settings, mut disk: Profile) -> Option<String> {
    if owner() != Some(&disk.owner) || (old.mini_start, old.mini_buffer) != (disk.login, disk.short)
    {
        return None;
    }
    disk.login = next.mini_start;
    disk.short = next.mini_buffer;
    Some(disk.encode())
}
pub fn save(old: &Settings, next: &Settings) -> bool {
    // Do not undo a manual edit or re-create a removed profile.
    let Some(body) = Profile::read().and_then(|p| changed(old, next, p)) else {
        return false;
    };
    os::atomic_report(FILE, &body)
}
#[cfg(test)]
pub fn write_test_fixture() {
    let path = os::app_path(FILE).unwrap();
    let parent = std::path::Path::new(&path)
        .parent()
        .unwrap()
        .file_name()
        .unwrap();
    assert!(parent == "station-color-test" || parent == "profile-test");
    assert!(os::write_new(&path, FIXTURE.as_bytes()));
    assert!(!os::write_new(&path, b"must not overwrite"));
    assert_eq!(std::fs::read(&path).unwrap(), FIXTURE.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn data_only_strict_identity() {
        assert!(parse(&format!("\u{feff}{}", FIXTURE.replace('\n', "\r\n"))).is_some());
        for bad in [
            FIXTURE.replace("Mini2.v1", "Mini2.v2"),
            FIXTURE.replace("=1\n", "=2\n"),
            FIXTURE.replace("TEST123", "A;command"),
            FIXTURE.replace("TEST123", ""),
            FIXTURE.replace("02:00:00:00:00:02", "ff:ff:ff:ff:ff:ff"),
            FIXTURE.replace("192.168.55.2", "8.8.8.8"),
            FIXTURE.replace("192.168.55.2", "127.0.0.1"),
            FIXTURE.replace(
                "01234567-0000-0001-0002-123456789001",
                "12345678-0001-0002-0003-123456789002",
            ),
            FIXTURE.replace("01234567", "XXXX4567"),
            format!("{FIXTURE}command=run\n"),
            format!("{FIXTURE}low_latency=0\n"),
            FIXTURE.repeat(10),
            FIXTURE.replace("device_id=TEST123\n", ""),
            FIXTURE.replace("low_latency=1\n", ""),
        ] {
            assert!(parse(&bad).is_none());
        }
    }
    #[test]
    fn profile_requires_no_other_audio_device() {
        let full = parse(FIXTURE).unwrap();
        assert!(full.owner.headset.is_some());
        assert_eq!(full.encode(), FIXTURE);
        let standalone = FIXTURE
            .lines()
            .filter(|line| !line.starts_with("headphone_output="))
            .collect::<std::vec::Vec<_>>()
            .join("\n");
        let mut p = parse(&standalone).unwrap();
        assert!(p.owner.headset.is_none());
        p.short = false;
        assert!(!p.encode().contains("headphone_output"));
        assert!(parse(&p.encode()) == Some(p));
        assert!(parse(&format!("{standalone}\nheadphone_output=\n")).is_none());
    }
    #[test]
    fn models_cannot_act_as_a_profile() {
        for input in [
            "traypods 1\nname Test\n",
            "v1 1 1 -55 1 medium bottom system 1 1 island\n",
            "[Mini2.v1]\n",
            "",
        ] {
            assert!(parse(input).is_none());
        }
        assert!(parse(&format!("{FIXTURE}script=custom.sh\n")).is_none());
        assert!(parse(&format!("{FIXTURE}device_id=ANOTHER\n")).is_none());
    }
    #[test]
    fn settings_are_separate_from_public_ini() {
        let prev = Settings::default();
        for login in [true, false] {
            for short in [true, false] {
                let cfg = Settings {
                    mini_start: login,
                    mini_buffer: short,
                    ..prev.clone()
                };
                let p = parse(FIXTURE).unwrap();
                let next = parse(&changed(&prev, &cfg, p.clone()).unwrap()).unwrap();
                assert!(next.owner == p.owner);
                assert_eq!((login, short), (next.login, next.short));
            }
        }
        let mut edited = parse(FIXTURE).unwrap();
        edited.login = false;
        assert!(changed(&prev, &prev, edited).is_none());
        let mut other = parse(FIXTURE).unwrap();
        other.owner.station = "Other".into();
        assert!(changed(&prev, &prev, other).is_none());
    }
    #[test]
    #[ignore = "run from an isolated profile-test directory"]
    fn two_files_can_be_changed_independently() {
        let path = std::path::PathBuf::from(os::app_path(FILE).unwrap());
        assert_eq!(path.parent().unwrap().file_name().unwrap(), "profile-test");
        let general = path.with_file_name("TrayPods.ini");
        let phase = std::env::var("TRAYPODS_PROFILE_PHASE").unwrap();
        if phase == "write" {
            write_test_fixture();
            let mut settings = Settings::load();
            assert!(settings.mini_start && settings.mini_buffer);
            settings.automatic = false;
            settings.island = true;
            assert!(settings.save());
            let before = std::fs::read(&general).unwrap();
            let mut next = settings.clone();
            next.mini_buffer = false;
            assert!(save(&settings, &next));
            assert_eq!(before, std::fs::read(&general).unwrap());
            let data = std::fs::read(&path).unwrap();
            next.threshold = -64;
            assert!(next.save());
            assert_eq!(data, std::fs::read(&path).unwrap());
            assert!(!save(&settings, &settings));
        } else {
            assert_eq!(phase, "read");
            let cfg = Settings::load();
            assert!(cfg.island && !cfg.automatic && cfg.mini_start && !cfg.mini_buffer);
            assert_eq!(cfg.threshold, -64);
            let before = std::fs::read(&general).unwrap();
            let mut next = cfg.clone();
            next.mini_buffer = true;
            next.mini_start = false;
            assert!(save(&cfg, &next));
            let from_disk = Profile::read().unwrap();
            assert!(from_disk.short && !from_disk.login);
            assert_eq!(before, std::fs::read(&general).unwrap());
            std::fs::write(&path, "corrupted-file").unwrap();
            assert!(!save(&next, &cfg));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "corrupted-file");
        }
    }
}
