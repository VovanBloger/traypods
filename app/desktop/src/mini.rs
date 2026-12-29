//! Bridge to the same Mini 2 controller as the original Rust client.
//! Only the paired endpoint can enter this path. Other stations, even with
//! the same display name, continue through the regular Windows audio route.
use crate::{
    audio::{self, Devices, Endpoint, System},
    control::{Control, Windows},
    devices::{Device, Kind},
    os::{self, Handle},
    player::Player,
    prefs::Settings,
    radio, station,
};
use core::ptr::null;
use windows_sys::{
    core::w,
    Win32::{Foundation::*, System::Threading::*},
};

const MUTEX: *const u16 = w!("Local\\Mini2Rust.Sender");

pub fn paired_device(d: &Device) -> bool {
    crate::profile::owner().is_some()
        && d.kind == Kind::Mini
        && d.bluetooth
        && !d.auxiliary
        && d.id.eq_ignore_ascii_case(audio::mini_id())
}

fn claim(name: *const u16) -> Option<Handle> {
    unsafe {
        let raw = CreateMutexW(null(), 0, name);
        let occupied = GetLastError() == ERROR_ALREADY_EXISTS;
        let handle = Handle::from(raw)?;
        (!occupied).then_some(handle)
    }
}

pub fn legacy_open() -> bool {
    unsafe {
        let m = OpenMutexW(0x0010_0000, 0, w!("Local\\Mini2Audio.Sender"));
        if m.is_null() {
            return GetLastError() != ERROR_FILE_NOT_FOUND;
        }
        CloseHandle(m);
        true
    }
}

pub struct Mini {
    pub control: Control<Windows>,
    player: Option<Player>,
    // Hold the same named object as the retired Rust executable until
    // pending work has been cancelled and the player has been released.
    _ownership: Option<Handle>,
}
impl Mini {
    pub fn open() -> Option<Self> {
        crate::profile::owner()?;
        if legacy_open() || !(audio::paired() || station::configured()) {
            return None;
        }
        let guard = claim(MUTEX)?;
        Some(Self {
            control: Control::new(Windows { simulation: None }),
            player: Some(Player::with_notifications()),
            _ownership: Some(guard),
        })
    }
    fn simulated(connected: bool) -> Self {
        let devices = Devices {
            connected,
            phones: true,
            phones_selected: true,
            mini_selected: false,
        };
        Self {
            control: Control::new(Windows {
                simulation: Some(devices),
            }),
            player: None,
            _ownership: None,
        }
    }
    pub fn start(&mut self, now: u64, login: bool, settings: &Settings) {
        if login && settings.mini_start {
            self.control.login(now);
        }
        self.buffer(settings.mini_buffer);
    }
    pub fn connecting(&self) -> bool {
        self.control.connecting()
    }
    pub fn buffer(&mut self, enabled: bool) {
        if let Some(p) = self.player.as_mut() {
            if enabled {
                p.resume()
            } else {
                p.pause()
            }
        }
    }
    pub fn tick_player(&mut self) {
        if let Some(p) = self.player.as_mut() {
            p.tick();
        }
    }
    pub fn changed(&self) {
        if let Some(player) = self.player.as_ref() {
            player.changed();
        }
    }
    pub fn pause(&mut self) {
        self.control.suspend();
        self.buffer(false);
    }
    pub fn resume(&mut self, now: u64, settings: &Settings) -> bool {
        let resumed = if settings.mini_start {
            self.control.resume(now)
        } else {
            self.control.wake(now, false)
        };
        if resumed {
            self.buffer(settings.mini_buffer);
        }
        resumed
    }
    pub fn interval(&self) -> u32 {
        if self.connecting() {
            35
        } else if self.control.watching() {
            150
        } else {
            0
        }
    }
    #[cfg(test)]
    pub fn fixture(connected: bool) -> Self {
        Self::simulated(connected)
    }
}
impl Drop for Mini {
    fn drop(&mut self) {
        self.control.cancel();
        if let Some(p) = self.player.as_mut() {
            p.shutdown();
        }
    }
}

/// Read-only diagnostics for the existing pairing and locally installed tools.
pub fn inspect() -> i32 {
    if crate::profile::owner().is_none() {
        return 36;
    }
    let Some(_apt) = audio::Apartment::enter() else {
        return 3;
    };
    if !audio::paired() || System.defaults().is_none() {
        return 31;
    }
    if crate::profile::owner().is_some_and(|p| p.headset.is_some()) && audio::vault().is_none() {
        return 32;
    }
    if !station::configured() {
        return 33;
    }
    match radio::inspect() {
        Some((true, true, true)) => 0,
        Some((true, false, _)) => 34,
        _ => 35,
    }
}

/// In-memory login, switch, suspend, resume and cancellation. No player,
/// UI, power request, radio control, system audio change or network call.
pub fn probe() -> i32 {
    let mut mini = Mini::simulated(true);
    let settings = Settings::default();
    let now = os::clock();
    mini.start(now, true, &settings);
    mini.control.tick(now);
    if !mini.control.snapshot().mini_selected {
        return 8;
    }
    mini.control.headphones();
    mini.pause();
    mini.control.tick(now + 200);
    if !mini.control.snapshot().phones_selected {
        return 9;
    }
    if !mini.resume(now + 500, &settings) {
        return 10;
    }
    mini.control.tick(now + 500);
    if !mini.control.snapshot().mini_selected {
        return 11;
    }
    mini.control.headphones();
    if mini.resume(now + 700, &settings) || !mini.control.snapshot().phones_selected {
        return 12;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_owner_across_both_programs() {
        let name = os::wide(&format!(
            "Local\\TrayPods.Mini2.Test.{}",
            std::process::id()
        ));
        let a = claim(name.as_ptr()).unwrap();
        assert!(claim(name.as_ptr()).is_none());
        drop(a);
        assert!(claim(name.as_ptr()).is_some());
    }
    #[test]
    fn start_and_resume_do_not_depend_on_generic_auto() {
        for start in [true, false] {
            for login in [true, false] {
                let cfg = Settings {
                    automatic: false,
                    mini_start: start,
                    ..Default::default()
                };
                let mut mini = Mini::simulated(true);
                mini.start(10, login, &cfg);
                mini.control.tick(10);
                assert_eq!(mini.control.snapshot().mini_selected, start && login);
                mini.control.headphones();
                mini.pause();
                assert!(mini.resume(150, &cfg));
                mini.control.tick(150);
                assert_eq!(mini.control.snapshot().mini_selected, start);
                mini.control.headphones();
                assert!(!mini.resume(225, &cfg));
                assert!(mini.control.snapshot().phones_selected);
                mini.control.speaker(230);
                assert!(mini.control.snapshot().mini_selected);
                assert!(mini.player.is_none() && mini._ownership.is_none());
            }
        }
        assert_eq!(probe(), 0);
    }
}
