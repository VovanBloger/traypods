//! This integration test runs only in an empty directory beside a copied test binary.
use super::*;
use crate::i18n::{active, Language};

#[test]
#[ignore = "isolated copy in language-test, synthetic audio and preferences only"]
fn language_round_trip_in_scratch_copy() {
    let file = std::path::PathBuf::from(os::app_path("TrayPods.ini").unwrap());
    assert_eq!(file.parent().unwrap().file_name().unwrap(), "language-test");
    assert!(!file.exists());
    let mut app = fixture(Settings::default(), station_fixture());
    let initial = app.settings.clone();
    let current = app.current.clone();
    let initial_preview = app.list[1].name.clone();
    let initial_timer = app.refresh_at;
    assert_eq!(initial.language, Language::WINDOWS);
    for (i, next) in [
        (2, Language::EN),
        (1, Language::RU),
        (2, Language::EN),
        (0, Language::WINDOWS),
        (2, Language::EN),
    ] {
        assert!(app.finish_menu(ui::LANGUAGE + i, None));
        let mut want = initial.clone();
        want.language = next;
        assert_eq!(app.settings, want);
        assert_eq!(Settings::load().encode(), want.encode());
        assert_eq!(active() == 1, next == Language::EN);
        assert_eq!(
            app.list[1].short_name(),
            if active() == 1 {
                "Station Mini 2"
            } else {
                "Станция Мини 2"
            }
        );
        assert_eq!(app.list[1].name, initial_preview);
        assert_eq!(app.current, current);
        assert_eq!(app.fake_level, Some((42, false)));
        assert!(app.pending.is_none() && app.job.is_none() && app.ble.is_none());
        assert_eq!(app.refresh_at, initial_timer);
        assert_eq!(app.ui.style, initial.style);
        assert_eq!(app.settings.rules, initial.rules);
    }
    // The actual tray command changes only this setting; loading the next
    // session from the same folder must keep it even after a language change.
    for automatic in [false, true, false] {
        let mut expected = app.settings.clone();
        expected.auto_updates = automatic;
        assert!(app.finish_menu(ui::UPDATE_AUTO, None));
        assert_eq!(app.settings, expected);
        assert_eq!(Settings::load().encode(), expected.encode());
        assert_eq!(app.current, current);
        assert_eq!(app.fake_level, Some((42, false)));
        assert!(!app.updater.busy());
    }
    assert!(app.finish_menu(ui::LANGUAGE + 1, None));
    assert!(!Settings::load().auto_updates);
    assert!(app.finish_menu(ui::LANGUAGE + 2, None));
    assert!(!Settings::load().auto_updates);
    // A fresh test process also has to read manual mode; it cannot reuse
    // the fixture's in-memory settings. Only the isolated test EXE runs.
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "manual_update_preference_on_cold_start"])
        .output()
        .unwrap();
    assert!(child.status.success());
    assert!(String::from_utf8_lossy(&child.stdout).contains("1 passed"));
    // Saving failed -> leave both runtime selection and disk contents in English.
    use std::os::windows::fs::OpenOptionsExt;
    let bytes = std::fs::read(&file).unwrap();
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&file)
        .unwrap();
    assert!(app.finish_menu(ui::LANGUAGE + 1, None));
    assert_eq!(active(), 1);
    assert_eq!(app.settings.language, Language::EN);
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert!(app.finish_menu(ui::UPDATE_AUTO, None));
    assert!(!app.settings.auto_updates);
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert_eq!(
        app.ui.popup.content.as_ref().unwrap().title,
        "Couldn't save settings"
    );
    assert_eq!(app.current, current);
    assert_eq!(app.fake_level, Some((42, false)));
    drop(lock);
    assert!(app.finish_menu(ui::UPDATE_AUTO, None));
    assert!(Settings::load().auto_updates);
    assert!(app.finish_menu(ui::LANGUAGE, None));
    assert_eq!(active(), 0);
    assert_eq!(std::fs::read(&file).unwrap(), initial.encode().as_bytes());
}

#[test]
#[ignore = "invoked by language_round_trip_in_scratch_copy, synthetic preferences only"]
fn manual_update_preference_on_cold_start() {
    let file = std::path::PathBuf::from(os::app_path("TrayPods.ini").unwrap());
    assert_eq!(file.parent().unwrap().file_name().unwrap(), "language-test");
    let settings = Settings::load();
    assert_eq!(settings.language, Language::EN);
    assert!(!settings.auto_updates);
    let mut u = crate::update::Updater::new(0);
    u.refresh_if_stale(u64::MAX, settings.auto_updates);
    let _ = u.poll(u64::MAX, settings.auto_updates);
    assert!(!u.busy());
}
