//! Optional end-to-end timing checks. Only hidden Win32 windows, unregistered
//! events and synthetic endpoints. No volume setter or system-wide key input.
use super::*;
use std::time::{Duration, Instant};

fn save(filename: &str, data: &str) {
    if let Some(path) = std::env::var_os("TRAYPODS_PREVIEW") {
        std::fs::write(std::path::PathBuf::from(path).join(filename), data).unwrap();
    }
}

#[test]
#[ignore = "100 asynchronous wake-ups on a private event, no live tray"]
fn menu_signal_latency() {
    if let Ok(dir) = std::env::var("TRAYPODS_FRAME_CACHE") {
        // Include the real disk lookup and decompression on the first build.
        // Reject an empty test folder rather than measuring placeholders.
        crate::library::with_cache(dir, || {
            benchmark_menu();
            for family in crate::mesh::Family::ALL {
                assert!(crate::library::cached(family).is_some());
            }
        })
    } else {
        benchmark_menu();
    }
}
fn benchmark_menu() {
    let mut a = fixture(Settings::default(), station_fixture());
    let stop = Handle::event().unwrap();
    let menu = Handle::auto_event().unwrap();
    let mut csv = String::from("run,latency_us,menu_ready_us\n");
    std::thread::scope(|s| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<()>(0);
        let (time, stamps) = std::sync::mpsc::channel();
        let handle = &menu;
        s.spawn(move || {
            while rx.recv().is_ok() {
                std::thread::sleep(Duration::from_millis(4));
                let t = Instant::now();
                handle.set();
                time.send(t).unwrap();
            }
        });
        let mut msg = MSG::default();
        for n in 0..100 {
            tx.send(()).unwrap();
            loop {
                match wait_input(&stop, Some(&menu)) {
                    1 => break,
                    2 => {
                        if unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
                            dispatch(&msg);
                        }
                    }
                    _ => panic!("unexpected wait result"),
                }
            }
            let end = Instant::now();
            let start = stamps.recv().unwrap();
            let us = end.duration_since(start).as_micros();
            assert!(a.menu());
            let ready = start.elapsed().as_micros();
            assert_eq!(a.ui.menus_built.get(), n + 1);
            csv.push_str(&format!("{n},{us},{ready}\n"));
        }
        drop(tx);
    });
    save("menu-signal.csv", &csv);
}

#[test]
#[ignore = "100 half-second volume bursts at each rate on a real hidden HWND"]
fn volume_bursts() {
    let mut a = fixture(Settings::default(), station_fixture());
    a.settings.hud = true;
    let mut csv =
        String::from("interval_ms,run,events,first_us,last_us,span_us,updates,max_gap_us\n");
    let mut msg = MSG::default();
    let notification = MSG {
        hwnd: a.ui.host,
        message: events::VOLUME,
        ..Default::default()
    };
    for n in 0..100 {
        for step in if n % 2 == 0 { [6, 45] } else { [45, 6] } {
            a.ui.hide();
            a.last_level = Some((0, false));
            let start = Instant::now();
            let mut due = 0;
            let mut count = 0;
            let mut changed = 0;
            let mut first = None;
            let mut sent = start;
            let mut max_gap = Duration::ZERO;
            loop {
                let now = Instant::now();
                if due < 500 && now.duration_since(start).as_millis() >= due {
                    if count > 0 {
                        max_gap = max_gap.max(now.duration_since(sent));
                    }
                    sent = now;
                    count += 1;
                    a.fake_level = Some((count, count % 2 == 1));
                    assert!(a.receive(&notification));
                    due += step;
                }
                let prev = a.last_level;
                if unsafe { PeekMessageW(&mut msg, a.ui.host, WM_TIMER, WM_TIMER, PM_REMOVE) } != 0
                {
                    assert!(a.receive(&msg));
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
                if prev != a.last_level {
                    changed += 1;
                    first.get_or_insert(start.elapsed());
                    assert_eq!(a.ui.popup.content.as_ref().unwrap().level, a.last_level);
                }
                if due >= 500 && !a.updates.armed && a.last_level == a.fake_level {
                    let last = sent.elapsed().as_micros();
                    let first = first.unwrap().as_micros();
                    assert_eq!(a.ui.popup.content.as_ref().unwrap().level, a.fake_level);
                    assert!(first < 500_000 && changed > 1);
                    csv.push_str(&format!(
                        "{step},{n},{count},{first},{last},{},{changed},{}\n",
                        sent.duration_since(start).as_micros(),
                        max_gap.as_micros()
                    ));
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(3), "stale level");
            }
        }
    }
    save("volume-bursts.csv", &csv);
}
