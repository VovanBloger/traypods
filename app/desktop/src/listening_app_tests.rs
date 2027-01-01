//! Menu routing with no I/O outside the hidden test windows.
use super::*;
use crate::noise::control::{Job, Reading, Target, CHOICES};
use std::{
    thread,
    time::{Duration, Instant},
};

const CMD: u32 = ui::FIRST + ui::ACTIONS * 3 + ui::NOISE;
fn paired() -> App {
    let mut list = station_fixture();
    let d = &mut list[3];
    d.kind = Kind::Max;
    d.apple = Some(0x200a);
    d.name = "AirPods Max".into();
    fixture(Settings::default(), list)
}
fn prepared(a: &App, confirm: bool) {
    let job = Job::simulated(
        &Target::new(&a.list[3]).unwrap(),
        Reading::Adaptive,
        confirm,
    )
    .unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    while job.current().is_none() {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(1));
    }
    a.ui.selected_mode.set(Some(job));
}
fn poll(a: &mut App) {
    let until = Instant::now() + Duration::from_secs(2);
    while a.mode_change.is_some() {
        assert!(Instant::now() < until);
        assert!(a.receive(&MSG {
            hwnd: a.ui.host,
            message: WM_TIMER,
            wParam: LISTENING_TIMER,
            ..Default::default()
        }));
        thread::sleep(Duration::from_millis(1));
    }
}
#[test]
fn confirmed_mode_only_never_becomes_device_selection_or_volume() {
    let mut a = paired();
    let prefs = a.settings.clone();
    let before = a.current.clone();
    for (i, (_, name)) in CHOICES.iter().enumerate() {
        for confirm in [true, false] {
            prepared(&a, confirm);
            assert!(a.finish_menu(CMD + i as u32, None));
            assert!(a.mode_change.is_some());
            poll(&mut a);
            let status = a.ui.popup.content.as_ref().unwrap();
            assert_eq!(status.title, "AirPods Max");
            assert_eq!(
                status.line,
                if confirm {
                    crate::i18n::text(*name)
                } else {
                    "Режим не подтверждён"
                }
            );
            assert_eq!(a.fake_level, Some((42, false)));
            assert_eq!(a.current, before);
            assert!(a.pending.is_none() && a.job.is_none());
            assert!(a.settings == prefs);
            a.dismiss();
            // A stale command alone cannot replay the earlier transaction.
            assert!(a.finish_menu(CMD + i as u32, None));
            assert!(a.mode_change.is_none() && a.ui.popup.content.is_none());
        }
    }
}
#[test]
fn model_replacement_suspend_or_disconnection_cancel_the_selection() {
    let mut a = paired();
    prepared(&a, true);
    a.list[3].apple = Some(0x201f);
    assert!(a.finish_menu(CMD + 2, None));
    assert!(a.mode_change.is_none());
    prepared(&a, true);
    assert!(a.finish_menu(CMD + 1, None));
    a.list[3].active = false;
    poll(&mut a);
    assert!(a.ui.popup.content.is_none());
    a.list[3].active = true;
    prepared(&a, true);
    assert!(a.finish_menu(CMD, None));
    assert!(a.mode_change.is_some());
    assert!(a.receive(&MSG {
        hwnd: a.ui.host,
        message: ui::PAUSE,
        ..Default::default()
    }));
    assert!(a.paused && a.mode_change.is_none());
    a.poll_mode();
    assert!(a.ui.popup.content.is_none());
}
