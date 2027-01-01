#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]
#![cfg_attr(not(test), windows_subsystem = "windows")]
#[macro_use]
extern crate alloc;
#[macro_use]
mod i18n;
mod app;
mod art;
#[cfg_attr(feature = "mini2", path = "../../src/audio.rs")]
#[cfg_attr(not(feature = "mini2"), path = "../../src/endpoints.rs")]
mod audio;
mod battery;
#[cfg(feature = "mini2")]
#[path = "../../src/blue.rs"]
mod blue;
mod card;
mod catalog;
#[path = "../../src/child.rs"]
mod child;
#[path = "../../src/com.rs"]
mod com;
#[cfg(feature = "mini2")]
#[path = "../../src/control.rs"]
mod control;
mod devices;
mod events;
mod kind;
mod library;
mod location;
mod mesh;
#[cfg(feature = "mini2")]
mod mini;
mod model_file;
mod models;
mod noise;
#[path = "../../src/os.rs"]
mod os;
mod placement;
#[cfg(feature = "mini2")]
#[path = "../../src/player.rs"]
mod player;
mod policy;
mod prefs;
#[cfg(feature = "mini2")]
mod profile;
#[cfg(feature = "mini2")]
#[path = "../../src/radio.rs"]
mod radio;
#[cfg(not(test))]
#[path = "../../src/runtime.rs"]
mod runtime;
mod startup;
#[cfg(feature = "mini2")]
#[path = "../../src/station.rs"]
mod station;
mod system_api;
mod theme;
mod ui;
mod update;
#[cfg(not(test))]
fn run() -> i32 {
    app::execute(&os::arguments())
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn read_audio() {
        let _a = crate::audio::Apartment::enter().unwrap();
        let current = crate::audio::current().unwrap();
        let devices = crate::devices::list().unwrap();
        for d in &devices {
            println!("kind={:?} BT={} active={} selected={} apple={:?} auxiliary={} battery={} reconnect={}",d.kind,d.bluetooth,d.active,current==d.id,d.apple,d.auxiliary,d.battery.is_some(),d.bluetooth && crate::audio::reconnect_output(&d.id,true));
        }
        assert!(devices.iter().any(|d| d.active && d.id == current));
        let volume = crate::devices::Volume::open(&current).unwrap();
        assert!(volume.read().is_some());
        let _rt = crate::events::Runtime::start().unwrap();
        let _events = crate::events::AudioEvents::start().unwrap();
        assert!(volume.subscribe());
        let ble = crate::events::Bluetooth::start().unwrap();
        let first = ble.status();
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            let mut msg = MSG::default();
            for _ in 0..50 {
                while PeekMessageW(&mut msg, core::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                windows_sys::Win32::System::Threading::Sleep(20);
            }
        }
        println!(
            "BLE initial={first} status={} stop={} CoreAudio connected",
            ble.status(),
            crate::events::ERROR.load(core::sync::atomic::Ordering::Acquire)
        );
        assert!(ble.running());
        volume.unsubscribe();
    }
}
