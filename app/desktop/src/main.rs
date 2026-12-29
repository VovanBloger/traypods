#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]
#![cfg_attr(not(test), windows_subsystem = "windows")]
#[macro_use]
extern crate alloc;
mod app;
mod art;
#[allow(dead_code)]
#[path = "../../src/endpoints.rs"]
mod audio;
mod battery;
mod card;
mod catalog;
#[path = "../../src/com.rs"]
mod com;
mod devices;
mod events;
mod kind;
mod mesh;
mod model_file;
mod models;
mod noise;
#[allow(dead_code)]
#[path = "../../src/os.rs"]
mod os;
mod placement;
mod policy;
mod prefs;
#[cfg(not(test))]
#[path = "../../src/runtime.rs"]
mod runtime;
mod theme;
mod ui;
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
