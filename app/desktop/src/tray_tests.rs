//! Win32 tests with synthetic endpoints. Never post input to the desktop,
//! subscribe to real Bluetooth events, register shortcuts or change audio.
use super::*;
#[path = "library/connection_tests.rs"]
mod connection_tests;
#[path = "language_app_tests.rs"]
mod languages;
#[cfg(feature = "airpods-controls")]
#[path = "listening_app_tests.rs"]
mod listening_cases;
#[cfg(feature = "device-catalog")]
#[path = "library/product_connection_tests.rs"]
mod product_connection_tests;
#[path = "timing_tests.rs"]
mod timing;

fn station_fixture() -> Vec<Device> {
    let make = |n: u8, kind: Kind, active: bool| Device {
        id: format!("{{0.0.0.00000000}}.{{aaaaaaaa-bbbb-cccc-dddd-{n:012}}}"),
        kind,
        active,
        name: "Test".into(),
        bluetooth: true,
        auxiliary: false,
        apple: None,
        battery: None,
    };
    let mut old = make(5, Kind::Tower, true);
    old.auxiliary = true;
    vec![
        make(1, Kind::Phones, true),
        make(2, Kind::Mini, true),
        make(3, Kind::Tower, false),
        make(4, Kind::Tower, true),
        old,
    ]
}

fn fixture(mut settings: Settings, list: Vec<Device>) -> App {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    ui.primary = settings.primary;
    ui.style = settings.style;
    settings.discover(&list);
    App {
        mode: Mode::Normal,
        paused: false,
        settings,
        current: list[0].id.clone(),
        list,
        volume: None,
        fake_level: Some((42, false)),
        last_level: Some((42, false)),
        updates: VolumeUpdates::default(),
        updater: Updater::new(u64::MAX),
        picker: None,
        #[cfg(feature = "airpods-controls")]
        mode_change: None,
        models: Default::default(),
        sink: None,
        ble: None,
        next_scan: u64::MAX,
        refresh_at: u64::MAX,
        presence: Presence::default(),
        pending: None,
        #[cfg(feature = "mini2")]
        mini: None,
        job: None,
        policy: Policy::default(),
        edit: None,
        card_id: String::new(),
        ui,
    }
}

#[test]
fn max_card_expires_stale_charge_and_prefers_new_windows_data() {
    let mut ds = station_fixture();
    ds[0].kind = Kind::Max;
    ds[0].apple = Some(0x200a);
    let id = ds[0].id.clone();
    let mut app = fixture(Settings::default(), ds);
    let sample = Sample {
        pid: 0x200a,
        color: 15,
        level: Some(90),
        case: None,
        open: true,
        rssi: -38,
    };
    let now = os::clock();
    let then = now.saturating_sub(29_100);
    app.presence.update(sample, then, -55);
    app.presence.update(sample, then + 100, -55);
    app.device_card(&id, None);
    let read = |app: &App| app.ui.popup.content.as_ref().unwrap().power;
    assert_eq!(read(&app), Some(Charge::Estimate(90, None)));
    app.sync_card_power(then + 30_100);
    assert_eq!(read(&app), None);
    app.list[0].battery = Some(93);
    app.sync_card_power(then + 30_110);
    assert_eq!(read(&app), Some(Charge::System(93)));
    app.ui.popup.preview = true;
    app.list[0].active = false;
    app.sync_card_power(then + 30_120);
    assert_eq!(read(&app), Some(Charge::System(93)));
    app.ui.popup.preview = false;
    app.sync_card_power(then + 30_130);
    assert_eq!(read(&app), None);
    assert_eq!(app.current, id);
}
#[test]
fn volume_timers_merge_and_cannot_cross_endpoints() {
    let mut q = VolumeUpdates::default();
    assert!(!q.queue(|_| false));
    assert!(!q.take(q.id));
    assert!(q.queue(|_| true));
    let old = q.id;
    for _ in 0..100 {
        assert!(q.queue(|_| panic!("deadline moved")));
    }
    assert!(q.take(old));
    assert!(q.queue(|_| true));
    assert!(!q.take(old));
    assert!(q.take(q.id));
    assert!(!q.take(q.id));
}

#[test]
fn available_is_distinct_from_selected_and_nearby() {
    let mut app = fixture(Settings::default(), station_fixture());
    let phones = app.current.clone();
    let mini = app.list[1].id.clone();
    let offline = app.list[2].id.clone();
    for (id, label, selected, connect) in [
        (&phones, "Подключены", true, false),
        (&mini, "Доступно", false, false),
        (&offline, "Обнаружены рядом", false, true),
    ] {
        app.device_card(id, None);
        let c = app.ui.popup.content.as_ref().unwrap();
        assert_eq!(c.line, label);
        assert_eq!(c.level.is_some(), selected);
        assert_eq!(c.connect, connect);
        assert_eq!(app.current, phones);
    }
    app.current = mini.clone();
    app.device_card(&mini, None);
    assert_eq!(app.ui.popup.content.as_ref().unwrap().line, "Подключена");
    app.device_card(&phones, None);
    assert_eq!(app.ui.popup.content.as_ref().unwrap().line, "Доступно");
    assert_eq!(app.current, mini);
}

#[test]
fn hud_disabled_keeps_mute_and_card_current_without_showing_a_popup() {
    let mut a = fixture(Settings::default(), station_fixture());
    a.settings.hud = false;
    a.fake_level = Some((10, true));
    a.show_volume(false);
    assert_eq!(a.last_level, a.fake_level);
    assert!(a.ui.popup.content.is_none());
    a.fake_level = Some((23, false));
    a.device_card(&a.current.clone(), None);
    assert_eq!(a.ui.popup.content.as_ref().unwrap().level, a.fake_level);
    a.fake_level = Some((23, true));
    a.show_volume(false);
    let card = a.ui.popup.content.as_ref().unwrap();
    assert!(matches!(card.panel, Panel::Device(_)));
    assert_eq!(card.level, a.fake_level);
    a.ui.hide();
    a.show_volume(true);
    assert!(matches!(
        a.ui.popup.content.as_ref().unwrap().panel,
        Panel::Volume(_)
    ));
    a.fake_level = Some((51, false));
    a.show_volume(false);
    assert_eq!(a.ui.popup.content.as_ref().unwrap().level, a.fake_level);
    a.fake_level = None;
    a.show_volume(false);
    assert!(a.ui.popup.content.is_none() && a.last_level.is_none());
    a.fake_level = Some((88, false));
    a.device_card(&a.list[1].id.clone(), None);
    assert!(a.ui.popup.content.as_ref().unwrap().level.is_none());
}

#[test]
fn selected_card_recovers_after_first_volume_read_fails() {
    let mut a = fixture(Settings::default(), station_fixture());
    a.settings.hud = false;
    a.fake_level = None;
    a.device_card(&a.current.clone(), None);
    assert_eq!(a.last_level, None);
    assert!(a.ui.popup.content.as_ref().unwrap().level.is_none());
    a.fake_level = Some((28, true));
    a.show_volume(false);
    let c = a.ui.popup.content.as_ref().unwrap();
    assert!(matches!(c.panel, Panel::Device(_)));
    assert_eq!(c.level, a.fake_level);
}

#[test]
fn dragging_is_immediate_and_stops_on_endpoint_change() {
    let mut a = fixture(Settings::default(), station_fixture());
    a.settings.hud = false;
    a.show_volume(true);
    let (l, r, y) = a.ui.popup.content.as_ref().unwrap().slider().unwrap();
    let dpi = a.ui.popup.dpi as i32;
    let point =
        |x: i32| ((((y * dpi + 95) / 96) << 16) | (((x * dpi + 95) / 96) & 0xffff)) as LPARAM;
    a.slider(point(l), true);
    assert!(a.ui.popup.dragging);
    assert_eq!(a.last_level, Some((0, false)));
    a.volume_change();
    a.slider(point(r + 10), false);
    assert_eq!(a.last_level, Some((100, false)));
    a.current = a.list[1].id.clone();
    a.slider(point(l), false);
    assert_eq!(a.fake_level, Some((100, false)));
    a.ui.popup.dragging = false;
    a.ui.hide();
}

#[test]
fn pending_volume_is_invalidated_on_rebind() {
    let mut a = fixture(Settings::default(), station_fixture());
    a.volume_change();
    let old = a.updates.id;
    assert!(a.updates.armed);
    a.unbind_volume();
    a.current = a.list[1].id.clone();
    a.volume_change();
    let mut timer = MSG {
        hwnd: a.ui.host,
        message: WM_TIMER,
        wParam: old,
        ..Default::default()
    };
    a.fake_level = Some((67, true));
    assert!(a.receive(&timer));
    assert!(a.ui.popup.content.is_none() && a.updates.armed);
    timer.wParam = a.updates.id;
    assert!(a.receive(&timer));
    assert_eq!(a.last_level, a.fake_level);
    assert!(!a.updates.armed);
}

#[test]
fn input_wait_wakes_for_menu_stop_and_window_messages() {
    let a = fixture(Settings::default(), station_fixture());
    let stop = Handle::event().unwrap();
    let menu = Handle::auto_event().unwrap();
    unsafe {
        assert_ne!(PostMessageW(a.ui.host, WM_NULL, 0, 0), 0);
    }
    assert_eq!(wait_input(&stop, None), 2);
    assert_eq!(wait_input(&stop, Some(&menu)), 2);
    menu.set();
    assert_eq!(wait_input(&stop, Some(&menu)), 1);
    menu.set();
    stop.set();
    assert_eq!(wait_input(&stop, Some(&menu)), 0);
    assert_eq!(wait_input(&stop, None), 0);
}

#[cfg(feature = "mini2")]
mod station_controls {
    use super::*;
    fn with_mini(connected: bool) -> App {
        let mut ds = station_fixture();
        ds[1].id = audio::mini_id().into();
        ds[1].active = connected;
        let mut app = fixture(Settings::default(), ds);
        app.settings.automatic = false;
        app.mini = Some(Mini::fixture(connected));
        app
    }

    // Post only the same power messages the hidden test HWND normally receives.
    // No OS power calls, subscriptions, audio setters, ADB or system hotkeys.
    fn power(app: &mut App, event: u32, expected: u32) {
        let host = app.ui.host;
        let mut msg = MSG::default();
        unsafe {
            SendMessageW(host, WM_POWERBROADCAST, event as usize, 0);
            assert_ne!(
                PeekMessageW(&mut msg, host, expected, expected, PM_REMOVE),
                0
            );
        }
        assert!(app.receive(&msg));
        assert!(app.sink.is_none() && app.ble.is_none() && app.volume.is_none());
        assert_eq!(unsafe { IsWindowVisible(app.ui.screen) }, 0);
    }

    #[test]
    fn repeat_suspend_resume_on_hidden_window() {
        let mut a = with_mini(true);
        a.settings.mini_start = true;
        for _ in 0..100 {
            power(&mut a, PBT_APMSUSPEND, ui::PAUSE);
            power(&mut a, PBT_APMRESUMEAUTOMATIC, ui::RESUME);
            let control = &mut a.mini.as_mut().unwrap().control;
            assert!(control.snapshot().mini_selected);
            control.headphones();
            power(&mut a, PBT_APMRESUMESUSPEND, ui::RESUME);
            assert!(a.mini.as_ref().unwrap().control.snapshot().phones_selected);
        }
    }

    #[test]
    fn mini_sleep_and_duplicate_resume_through_the_real_window_proc() {
        for enabled in [true, false] {
            let mut app = with_mini(true);
            app.settings.mini_start = enabled;
            let before = app.settings.clone();
            power(&mut app, PBT_APMSUSPEND, ui::PAUSE);
            assert!(app.paused);
            power(&mut app, PBT_APMRESUMEAUTOMATIC, ui::RESUME);
            assert!(!app.paused);
            let ctl = &mut app.mini.as_mut().unwrap().control;
            assert_eq!(ctl.snapshot().mini_selected, enabled);
            ctl.headphones();
            power(&mut app, PBT_APMRESUMESUSPEND, ui::RESUME);
            assert!(
                app.mini
                    .as_ref()
                    .unwrap()
                    .control
                    .snapshot()
                    .phones_selected
            );
            power(&mut app, PBT_APMSUSPEND, ui::PAUSE);
            power(&mut app, PBT_APMRESUMEAUTOMATIC, ui::RESUME);
            assert_eq!(
                app.mini.as_ref().unwrap().control.snapshot().mini_selected,
                enabled
            );
            assert_eq!(app.settings, before);
        }
    }

    #[test]
    fn login_while_devices_are_not_yet_listed() {
        let mut app = with_mini(false);
        app.list.clear();
        let t = os::clock();
        app.mini.as_mut().unwrap().start(t, true, &app.settings);
        app.poll_mini(t);
        assert_eq!(app.pending_target(), Some(audio::mini_id()));
        assert_eq!(app.mini.as_ref().unwrap().interval(), 35);
        assert!(app.pending.is_none() && app.job.is_none());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(4);
        while app.pending_target().is_some() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(20));
            app.poll_mini(os::clock());
        }
        let m = app.mini.as_ref().unwrap();
        assert!(m.control.snapshot().mini_selected);
        assert_eq!(m.interval(), 150);
        app.poll_mini(os::clock() + 6100);
        assert_eq!(app.mini.as_ref().unwrap().interval(), 0);
    }

    #[test]
    fn mini_connect_cancel_and_late_arrivals_are_isolated() {
        let mut app = with_mini(false);
        let action = ui::FIRST + ui::ACTIONS;
        assert!(app.menu_action(action));
        assert_eq!(app.pending_target(), Some(audio::mini_id()));
        assert!(app.pending.is_none() && app.job.is_none());
        assert_eq!(app.ui.popup.content.as_ref().unwrap().line, "Подключение…");
        assert!(app.menu_action(action));
        assert!(app.menu_action(ui::CANCEL));
        assert!(app.pending_target().is_none() && app.ui.popup.content.is_none());
        app.poll_mini(os::clock() + 40000);
        assert!(
            app.mini
                .as_ref()
                .unwrap()
                .control
                .snapshot()
                .phones_selected
        );
        app.list[1].active = true;
        app.settings.automatic = true;
        app.settings.edit(audio::mini_id()).unwrap().auto = true;
        app.arrived(1, os::clock(), false);
        assert!(app.ui.popup.content.is_none());
        assert!(app.job.is_none());
    }

    #[test]
    fn manual_mini_command_is_scoped_to_the_paired_bluetooth_endpoint() {
        let mut app = with_mini(true);
        app.settings.mini_start = false;
        let mut d = app.list[1].clone();
        assert!(mini::paired_device(&d));
        d.name = "Станция Мини 2".into();
        d.id = app.list[2].id.clone();
        assert!(!mini::paired_device(&d));
        d.id = audio::mini_id().into();
        d.auxiliary = true;
        assert!(!mini::paired_device(&d));
        d.auxiliary = false;
        d.bluetooth = false;
        assert!(!mini::paired_device(&d));
        app.command(audio::mini_id());
        assert!(app.mini.as_ref().unwrap().control.snapshot().mini_selected);
        assert!(app.job.is_none() && app.pending.is_none());
    }
}
#[test]
fn clicks_build_the_native_menu_with_no_side_effects() {
    use windows_sys::Win32::UI::Shell::NIN_SELECT;
    let mut app = fixture(Settings::default(), station_fixture());
    let initial = app.settings.clone();
    let host = app.ui.host;
    let mut msg = MSG::default();
    for posted in [false, true] {
        for (v4, events) in [
            (true, &[WM_LBUTTONUP, NIN_SELECT][..]),
            (true, &[WM_RBUTTONUP, WM_CONTEXTMENU][..]),
            (true, &[NIN_SELECT + 1][..]),
            (false, &[WM_LBUTTONUP][..]),
            (false, &[WM_RBUTTONUP][..]),
        ] {
            app.ui.set_fixture_protocol(v4);
            let before = app.ui.menus_built.get();
            for event in events {
                let wp = if v4 { 0x00d000b0 } else { ui::ID as usize };
                let lp = (*event | if v4 { ui::ID << 16 } else { 0 }) as LPARAM;
                unsafe {
                    if posted {
                        assert_ne!(PostMessageW(host, ui::TRAY, wp, lp), 0);
                    } else {
                        SendMessageW(host, ui::TRAY, wp, lp);
                    }
                }
            }
            let mut messages = 0;
            while unsafe { PeekMessageW(&mut msg, host, ui::TRAY, ui::TRAY_OPEN, PM_REMOVE) } != 0 {
                messages += 1;
                assert!(messages <= 8, "recursive tray dispatch");
                assert!(app.receive(&msg));
            }
            assert_eq!(app.ui.menus_built.get(), before + 1);
            assert_eq!(initial, app.settings);
            assert_eq!(app.current, app.list[0].id);
            assert!(app.pending.is_none() && app.job.is_none());
            assert!(app.ble.is_none() && app.volume.is_none());
        }
    }
}

#[test]
fn closing_from_menu_stops_the_event_loop_without_changing_output() {
    let mut app = fixture(Settings::default(), station_fixture());
    let settings = app.settings.clone();
    let current = app.current.clone();
    assert!(app.menu_action(0)); // dismissal only
    assert!(!app.menu_action(ui::EXIT));
    assert_eq!(app.settings, settings);
    assert_eq!(app.current, current);
    assert_eq!(app.last_level, Some((42, false)));
    assert!(app.job.is_none() && app.pending.is_none());
}

#[test]
fn fifine_menu_and_card_agree_without_routing_or_cycling() {
    let mut ds = station_fixture();
    ds[0].name = "Vault White".into();
    ds[0].bluetooth = false;
    let mic = &mut ds[4];
    mic.kind = Kind::Speaker;
    mic.bluetooth = false;
    mic.name = "fifine  Microphone".into();
    let mut app = fixture(Settings::default(), ds);
    let current = app.current.clone();
    let id = app.list[4].id.clone();
    assert_eq!(app.appearance(&app.list[0]), Appearance::Vault);
    let key = ui::FIRST + 4 * ui::ACTIONS;
    for (index, shade) in FifineColor::ALL.into_iter().enumerate() {
        let rule = app.settings.edit(&id).unwrap();
        assert!(!rule.auto && !rule.in_cycle);
        assert!(app.settings.station_color(&app.list[4]).is_none());
        app.settings.edit(&id).unwrap().finish = index as u8;
        let rows = app.ui.verify_color_menu(&app.list, &app.settings);
        assert_eq!(rows[3].1, [key + ui::COLOR, key + ui::COLOR + 1]);
        assert!(app.menu_action(key + 4));
        assert_eq!(
            app.ui.popup.content.as_ref().unwrap().appearance,
            Appearance::Fifine(shade)
        );
        assert_eq!(app.current, current);
        assert!(app.pending.is_none() && app.job.is_none());
        app.dismiss();
    }
    app.settings.edit(&id).unwrap().finish = 11;
    assert_eq!(
        app.appearance(&app.list[4]),
        Appearance::Fifine(FifineColor::Black)
    );
}

#[test]
fn native_menu_keeps_independent_entries_and_excludes_auxiliary() {
    let app = fixture(Settings::default(), station_fixture());
    let rows = app.ui.verify_color_menu(&app.list, &app.settings);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].0, "Станция Мини 2  ·  Белый");
    assert_eq!(rows[1].0, "Станция Макс №1  ·  Тёмно-синий");
    assert_eq!(rows[2].0, "Станция Макс №2  ·  Тёмно-синий");
    let mut swapped = app.list.clone();
    swapped.swap(2, 3);
    let reversed = app.ui.verify_color_menu(&swapped, &app.settings);
    assert_eq!(rows[1].0, reversed[2].0);
    assert!(app
        .ui
        .verify_color_menu(&app.list[..1], &app.settings)
        .is_empty());
}

#[test]
#[ignore = "run the test executable in an empty scratch directory, never beside the app"]
fn tray_save_restart() {
    let file = std::path::PathBuf::from(os::app_path("TrayPods.ini").unwrap());
    assert_eq!(
        file.parent().unwrap().file_name().unwrap(),
        "station-color-test"
    );
    let ds = station_fixture();
    #[cfg(feature = "mini2")]
    let ds = {
        let mut ds = ds;
        ds[1].id = audio::mini_id().into();
        ds
    };
    let mut ds = ds;
    let phase = std::env::var("TRAYPODS_COLOR_TEST").unwrap();
    if phase == "write" {
        assert!(!file.exists());
        #[cfg(feature = "mini2")]
        crate::profile::write_test_fixture();
        let mut app = fixture(Settings::default(), ds);
        app.settings.automatic = false;
        #[cfg(feature = "mini2")]
        assert!(app.menu_action(ui::MINI_START));
        #[cfg(feature = "mini2")]
        assert!(app.menu_action(ui::MINI_BUFFER));
        #[cfg(feature = "mini2")]
        assert!(!app.settings.mini_start && !app.settings.mini_buffer);
        // Only the USB headphones and Mini are in the rotation. One other
        // station is offline, one is active, and an auxiliary device exists.
        let mut selection = app.settings.clone();
        for index in [2, 3] {
            selection.edit(&app.list[index].id).unwrap().in_cycle = false;
        }
        // Esc dismisses the menu without discarding either check mark.
        assert!(app.finish_menu(0, Some(selection)));
        assert_eq!(
            app.settings.next(&app.list, &app.list[0].id).unwrap().id,
            app.list[1].id
        );
        assert_eq!(
            app.settings.next(&app.list, &app.list[1].id).unwrap().id,
            app.list[0].id
        );
        assert_eq!(app.current, app.list[0].id);
        assert_eq!(app.last_level, Some((42, false)));
        assert!(!app.settings.rule(&app.list[2].id).unwrap().in_cycle);
        assert_eq!(app.settings, Settings::load());
        let id = app.list[3].id.clone();
        app.settings.edit(&id).unwrap().hot = Chord::new(3, 0x31);
        let rows = app.ui.verify_color_menu(&app.list, &app.settings);
        for (i, target) in [(0, 3), (1, 0), (2, 2)] {
            assert!(app.menu_action(rows[i].1[target]));
            let card = app.ui.popup.content.as_ref().unwrap();
            assert!(!card.connect);
            assert_eq!(
                card.appearance,
                Appearance::Station(StationColor::ALL[target])
            );
            assert_eq!(app.current, app.list[0].id);
            assert_eq!(app.last_level, Some((42, false)));
            assert!(app.job.is_none() && app.pending.is_none());
            assert_eq!(unsafe { IsWindowVisible(app.ui.screen) }, 0);
            assert_eq!(Settings::load(), app.settings);
        }
        assert!(file.is_file());
        let previous = app.card_id.clone();
        for cmd in [
            ui::CARD_SIZE + 2,
            ui::CARD_POSITION + 6,
            ui::CARD_THEME,
            ui::CARD_THEME + 2,
            ui::CARD_THEME + 1,
            ui::CURSOR,
            ui::CARD_PREVIEW,
        ] {
            assert!(app.menu_action(cmd));
            assert_eq!(app.card_id, previous);
            assert!(app.ui.popup.preview);
            if (ui::CARD_THEME..ui::CARD_THEME + 3).contains(&cmd) {
                let chosen = Theme::ALL[(cmd - ui::CARD_THEME) as usize];
                assert_eq!(app.settings.style.theme, chosen);
                if chosen != Theme::Windows {
                    assert_eq!(app.ui.popup.dark(), chosen == Theme::Dark);
                }
            }
            let example = app.ui.popup.content.as_ref().unwrap();
            assert!(!example.connect && example.level.is_none());
            assert_eq!(example.line, "Предпросмотр");
            assert!(app.pending.is_none() && app.job.is_none());
            assert_eq!(app.current, app.list[0].id);
            assert_eq!(app.last_level, Some((42, false)));
            assert_eq!(app.settings, Settings::load());
            assert_eq!(app.settings.style, app.ui.style);
            assert_eq!(app.settings.primary, app.ui.primary);
        }
    } else {
        assert_eq!(phase, "read");
        ds.swap(2, 3);
        let app = fixture(Settings::load(), ds);
        assert_eq!(app.ui.style.size, CardSize::Large);
        assert_eq!(app.ui.style.position, Position::BottomRight);
        assert_eq!(app.ui.style.theme, Theme::Dark);
        assert!(!app.ui.primary);
        assert!(!app.settings.automatic);
        #[cfg(feature = "mini2")]
        assert!(!app.settings.mini_start && !app.settings.mini_buffer);
        assert_eq!(
            app.settings.next(&app.list, &app.list[1].id).unwrap().id,
            app.list[0].id
        );
        assert!(!app.settings.rule(&app.list[2].id).unwrap().in_cycle);
        assert!(!app.settings.rule(&app.list[3].id).unwrap().in_cycle);
        assert_eq!(
            app.settings.rule(&app.list[2].id).unwrap().hot,
            Chord::new(3, 0x31)
        );
        let rows = app.ui.verify_color_menu(&app.list, &app.settings);
        assert_eq!(rows[0].0, "Станция Мини 2  ·  Бордовый");
        assert_eq!(rows[1].0, "Станция Макс №2  ·  Графитовый");
        assert_eq!(rows[2].0, "Станция Макс №1  ·  Белый");
        // Simulate a locked configuration. The old check mark and file survive.
        use std::os::windows::fs::OpenOptionsExt;
        let mut app = app;
        let original = app.settings.clone();
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&file)
            .unwrap();
        #[cfg(feature = "mini2")]
        {
            // A locked general file must not block the Mini 2 settings.
            let profile = file.with_file_name("Mini2.ini");
            let unchanged = std::fs::read(&file).unwrap();
            for cmd in [ui::MINI_START, ui::MINI_BUFFER] {
                assert!(app.menu_action(cmd));
                assert_ne!(app.settings, original);
                assert_eq!(app.settings, Settings::load());
                assert_eq!(std::fs::read(&file).unwrap(), unchanged);
                assert!(app.menu_action(cmd));
                assert_eq!(app.settings, original);
            }
            // Conversely, a locked station profile must not be overwritten.
            let original_data = std::fs::read(&profile).unwrap();
            let guard = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&profile)
                .unwrap();
            for cmd in [ui::MINI_START, ui::MINI_BUFFER] {
                assert!(app.menu_action(cmd));
                assert_eq!(app.settings, original);
                assert_eq!(std::fs::read(&profile).unwrap(), original_data);
            }
            drop(guard);
        }
        assert_eq!(app.settings, original);
        // A failed change must not replace the error with the previous radius,
        // or cancel an unrelated connection while automatic selection is off.
        assert!(app.menu_action(ui::RADIUS));
        assert_eq!(
            app.ui.popup.content.as_ref().unwrap().title,
            tr!(SettingsNotSaved)
        );
        assert_eq!(app.settings, original);
        assert!(!app.settings.automatic);
        app.pending = Some(Request {
            target: app.list[2].id.clone(),
            previous: app.current.clone(),
            until: u64::MAX,
        });
        assert!(app.menu_action(ui::AUTO));
        assert!(app.pending.take().is_some());
        assert_eq!(app.settings, original);
        assert!(app.menu_action(ui::FIRST + 2));
        assert_eq!(app.settings, original);
        let mut edited = original.clone();
        for index in [0, 1] {
            edited.edit(&app.list[index].id).unwrap().in_cycle = false;
        }
        assert!(app.finish_menu(0, Some(edited)));
        assert_eq!(app.settings, original);
        assert_eq!(Settings::load(), original);
        assert_eq!(
            app.ui.popup.content.as_ref().unwrap().title,
            "Выходы не сохранены"
        );
        assert!(app.menu_action(ui::CARD_THEME));
        assert_eq!(app.settings, original);
        assert_eq!(app.ui.style.theme, Theme::Dark);
        assert!(app.ui.popup.dark());
        assert!(app.menu_action(ui::CARD_POSITION));
        assert_eq!(app.settings, original);
        assert_eq!(app.ui.style, original.style);
        assert_eq!(
            app.ui.popup.content.as_ref().unwrap().title,
            "Карточка не сохранена"
        );
        assert!(app.menu_action(rows[0].1[0]));
        drop(lock);
        assert_eq!(app.settings, original);
        assert_eq!(Settings::load(), original);
        assert_eq!(
            app.ui.popup.content.as_ref().unwrap().title,
            "Цвет не сохранён"
        );
        for (i, c) in [
            (1, StationColor::Burgundy),
            (2, StationColor::Graphite),
            (3, StationColor::White),
        ] {
            assert_eq!(app.appearance(&app.list[i]), Appearance::Station(c));
        }
    }
}

#[test]
fn preview_tracks_the_output_and_ignores_arrival_during_editing() {
    let mut ds = station_fixture();
    ds[0].name = "Vault White".into();
    ds[0].bluetooth = false;
    ds[3].kind = Kind::Max;
    ds[3].apple = Some(0x200a);
    let mut app = fixture(Settings::default(), ds);
    app.settings.automatic = false;
    for i in [0, 3, 1] {
        let id = app.list[i].id.clone();
        app.current = id.clone();
        let other = if i == 0 { 3 } else { 0 };
        app.card_id = app.list[other].id.clone();
        let last = app.card_id.clone();
        for (slot, size) in CardSize::ALL.into_iter().enumerate() {
            // No config file access. The scratch-process test covers writes.
            app.ui.style.size = size;
            app.settings.style.size = size;
            assert!(app.menu_action(ui::CARD_SIZE + slot as u32));
            app.arrived(other, os::clock(), false);
            let card = app.ui.popup.content.as_ref().unwrap();
            assert!(app.ui.popup.preview);
            assert_eq!(card.panel, Panel::Device(app.list[i].kind));
            assert_eq!(card.title, app.list[i].card_name());
            assert_eq!(card.appearance, app.appearance(&app.list[i]));
            assert!(card.level.is_none() && !card.connect);
            assert_eq!(app.current, id);
            assert_eq!(app.card_id, last);
            assert_eq!(app.last_level, Some((42, false)));
            assert!(app.pending.is_none() && app.job.is_none());
        }
    }
}

#[test]
fn app_receives_windows_theme_change_without_routing_or_restarting() {
    let mut app = fixture(Settings::default(), station_fixture());
    app.settings.automatic = false;
    let before = app.settings.clone();
    assert!(app.menu_action(ui::CARD_PREVIEW));
    let light = theme::windows_light();
    assert_eq!(app.ui.popup.dark(), !light);
    for (host, event) in [
        (app.ui.host, WM_SETTINGCHANGE),
        (app.ui.screen, WM_THEMECHANGED),
        (app.ui.host, WM_SYSCOLORCHANGE),
    ] {
        app.ui.refresh_theme(|| !light);
        assert_eq!(app.ui.popup.dark(), light);
        let mut msg = MSG::default();
        unsafe {
            SendMessageW(host, event, 0, 0);
            assert_ne!(
                PeekMessageW(
                    &mut msg,
                    host,
                    ui::REFRESH_THEME,
                    ui::REFRESH_THEME,
                    PM_REMOVE
                ),
                0
            );
        }
        assert!(app.receive(&msg));
        assert_eq!(app.ui.popup.dark(), !light);
        assert_eq!(app.settings, before);
        assert!(app.ui.popup.preview);
        assert_eq!(app.current, app.list[0].id);
        assert_eq!(app.last_level, Some((42, false)));
        assert!(app.job.is_none() && app.pending.is_none());
    }
}
#[test]
#[ignore = "show one inert card without binding real devices, hotkeys or Bluetooth"]
#[cfg(feature = "mini2")]
fn live_card_example() {
    assert_eq!(
        std::env::var("TRAYPODS_VISUAL_CHECK").as_deref(),
        Ok("once")
    );
    let mut ds = station_fixture();
    ds[0].kind = Kind::Max;
    ds[0].active = false;
    ds[0].apple = Some(0x200a);
    let mut app = fixture(Settings::default(), ds);
    app.settings.automatic = false;
    app.ui.offscreen = false;
    let state = app.settings.clone();
    assert!(app.menu_action(ui::CARD_PREVIEW));
    println!(
        "theme={:?} resolved_dark={}",
        app.ui.style.theme,
        app.ui.popup.dark()
    );
    assert_eq!(app.ui.popup.dark(), !theme::windows_light());
    app.paused = true;
    let start = std::time::Instant::now();
    let mut checked = false;
    let mut msg = MSG::default();
    let mut first_second = 0;
    while app.ui.popup.content.is_some() && start.elapsed().as_millis() < 6900 {
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            assert!(app.receive(&msg));
        }
        let ms = start.elapsed().as_millis();
        if !checked && ms >= 550 {
            super::live::check_overlay(&app);
            checked = true;
        }
        if ms <= 1000 {
            first_second = app.ui.frames;
        }
        unsafe { Sleep(1) }
    }
    assert!(checked && app.ui.popup.content.is_none());
    assert_eq!(app.settings, state);
    assert!(app.ble.is_none() && app.volume.is_none() && app.sink.is_none());
    assert!(app.pending.is_none() && app.job.is_none());
    println!(
        "native preview frames in first second={first_second}, lifetime={}ms",
        start.elapsed().as_millis()
    );
}
#[test]
#[ignore = "read only: build the native menus for the local audio endpoints"]
fn local_palette_inventory() {
    let _com = audio::Apartment::enter().unwrap();
    let current = audio::current().unwrap();
    let ds = devices::list().unwrap();
    let mut settings = Settings::default();
    settings.automatic = false;
    settings.discover(&ds);
    let ui = Ui::new().unwrap();
    let now = std::time::Instant::now();
    let rows = ui.verify_color_menu(&ds, &settings);
    println!(
        "menu build and check {}us, {} palettes",
        now.elapsed().as_micros(),
        rows.len()
    );
    for (name, ids) in rows {
        println!("{} — {} choices", name, ids.len());
    }
    for d in ds
        .iter()
        .filter(|d| d.kind.station_default().is_some() || d.apple.is_some() || d.id == current)
    {
        println!(
            "kind={:?} bluetooth={} PID={:04X} active={} selected={} color={:?}",
            d.kind,
            d.bluetooth,
            d.apple.unwrap_or(0),
            d.active,
            d.id == current,
            settings.station_color(d)
        );
    }
    assert_eq!(audio::current().as_ref(), Some(&current));
}

#[test]
#[ignore = "read the default endpoint and draw only to our hidden test window"]
fn local_volume_panel() {
    let _com = audio::Apartment::enter().unwrap();
    let current = audio::current().unwrap();
    let mut app = fixture(Settings::default(), devices::list().unwrap());
    app.settings.automatic = false;
    app.current = current.clone();
    app.volume = Some(Volume::open(&current).unwrap());
    let d = app.device(&current).unwrap();
    let vault = d.vault_white();
    let expected = (d.kind, app.appearance(d), d.short_name().to_owned());
    let level = app.volume.as_ref().unwrap().read().unwrap();
    let t = std::time::Instant::now();
    app.show_volume(true);
    let first = t.elapsed().as_micros();
    let panel = app.ui.popup.content.as_ref().unwrap();
    assert_eq!(panel.panel, Panel::Volume(expected.0));
    assert_eq!(panel.appearance, expected.1);
    assert_eq!(panel.title, expected.2);
    assert_eq!(panel.level, Some(level));
    if vault {
        assert_eq!(panel.appearance, Appearance::Vault);
    }
    let t = std::time::Instant::now();
    for _ in 0..20 {
        app.show_volume(true);
    }
    println!(
        "device {:?} {:?}, dark={}, dpi={}, first={}us, repeats={}us",
        expected.0,
        expected.1,
        app.ui.popup.dark(),
        app.ui.popup.dpi,
        first,
        t.elapsed().as_micros() / 20
    );
    assert_eq!(unsafe { IsWindowVisible(app.ui.screen) }, 0);
    app.ui.hide();
    app.settings.island = true;
    app.show_volume(true);
    let stamp = os::clock();
    let t = std::time::Instant::now();
    for frame in 1..=90 {
        app.ui.paint(stamp + frame * 16, true);
        let panel = app.ui.popup.content.as_ref().unwrap();
        assert_eq!(panel.panel, Panel::Island(expected.0));
        assert_eq!(panel.appearance, expected.1);
        assert_eq!(panel.title, expected.2);
        assert_eq!(panel.level, Some(level));
        if frame == 64 {
            assert_eq!(app.ui.popup.hit_slider(173, 62, false), Some(50));
        }
        assert_eq!(unsafe { IsWindowVisible(app.ui.screen) }, 0);
    }
    let sample = t.elapsed().as_micros() / 90;
    app.ui.paint(stamp + 1900, false);
    assert!(app.ui.popup.content.is_none());
    println!(
        "island {:?} 90 frames, {}us average, volume={} mute={} unchanged",
        expected.0, sample, level.0, level.1
    );
    assert_eq!(app.volume.as_ref().unwrap().read(), Some(level));
    assert_eq!(audio::current().as_ref(), Some(&current));
    assert!(app.pending.is_none() && app.job.is_none());
}

#[test]
#[ignore = "read only Windows output and volume, render all sizes offscreen"]
fn local_preview_sizes() {
    use crate::audio::{Endpoint, System};
    let _com = audio::Apartment::enter().unwrap();
    let defaults = System.defaults().unwrap();
    let mut app = fixture(Settings::default(), devices::list().unwrap());
    app.current = defaults[0].clone();
    let volume = Volume::open(&app.current).unwrap();
    let before = volume.read().unwrap();
    let d = app.device(&app.current).unwrap().clone();
    for (slot, size) in CardSize::ALL.into_iter().enumerate() {
        app.settings.style.size = size;
        app.ui.style.size = size;
        assert!(app.menu_action(ui::CARD_SIZE + slot as u32));
        let preview = app.ui.popup.content.as_ref().unwrap();
        assert!(app.ui.popup.preview && !preview.connect && preview.level.is_none());
        assert_eq!(preview.title, d.card_name());
        assert_eq!(preview.panel, Panel::Device(d.kind));
        assert_eq!(unsafe { IsWindowVisible(app.ui.screen) }, 0);
        assert_eq!(System.defaults().unwrap(), defaults);
        assert_eq!(volume.read(), Some(before));
        assert!(app.pending.is_none() && app.job.is_none());
        println!(
            "preview {:?} size={:?} volume={} unchanged",
            d.kind, size, before.0
        );
    }
}

#[test]
#[ignore = "read the current Windows output and volume for an installation check"]
fn output_snapshot() {
    use crate::audio::{Endpoint, System};
    let _com = audio::Apartment::enter().unwrap();
    let defaults = System.defaults().unwrap();
    let list = devices::list().unwrap();
    let d = list
        .iter()
        .find(|d| d.active && d.id == defaults[0])
        .unwrap();
    let level = Volume::open(&d.id).unwrap().read().unwrap();
    assert_eq!(defaults, System.defaults().unwrap());
    #[cfg(feature = "mini2")]
    {
        let connected = list.iter().any(|d| mini::paired_device(d) && d.active);
        let vault = audio::vault().is_some_and(|id| id == d.id);
        println!("audio-check kind={:?} vault={vault} station={} volume={} mute={} callsSeparate={} miniConnected={connected}",d.kind,mini::paired_device(d),level.0,level.1,defaults[0]!=defaults[2]);
    }
    #[cfg(not(feature = "mini2"))]
    println!(
        "audio-check kind={:?} volume={} mute={} callsSeparate={}",
        d.kind,
        level.0,
        level.1,
        defaults[0] != defaults[2]
    );
}
#[test]
#[ignore = "inspect the paired speaker and active USB output without requesting a connection"]
#[cfg(feature = "mini2")]
fn handover_check() {
    use crate::audio::{Endpoint, System};
    let _com = audio::Apartment::enter().unwrap();
    let defaults = System.defaults().unwrap();
    let vault = audio::vault().expect("USB receiver is unavailable");
    assert!(
        defaults[0].eq_ignore_ascii_case(&vault),
        "default changed, preserve the user's choice"
    );
    let level = Volume::open(&vault).unwrap().read().unwrap();
    let list = devices::list().unwrap();
    assert_eq!(
        list.iter()
            .filter(|d| mini::paired_device(d) && d.active)
            .count(),
        1
    );
    assert!(audio::connected() && crate::station::configured());
    assert!(list.iter().any(|d| d.id == vault && d.active));
    assert_eq!(defaults, System.defaults().unwrap());
    assert_eq!(level, Volume::open(&vault).unwrap().read().unwrap());
    println!(
        "vault-selected mini-connected volume={} muted={} separate-calls={}",
        level.0,
        level.1,
        defaults[0] != defaults[2]
    );
}

#[test]
fn selected_device_hover_reveals_controls_but_blank_area_cannot_set_volume() {
    let mut a = fixture(Settings::default(), station_fixture());
    let id = a.current.clone();
    a.device_card(&id, None);
    let now = os::clock();
    a.ui.paint(now + 615, true);
    let dpi = a.ui.popup.dpi as i32;
    let point = |x: i32| ((((293 * dpi + 95) / 96) << 16) | ((x * dpi + 95) / 96)) as LPARAM;
    let at = point(157);
    assert!(!a.ui.popup.inline_controls());
    a.slider(at, true);
    assert!(!a.ui.popup.dragging);
    assert_eq!(a.fake_level, Some((42, false)));
    a.ui.hover_controls(at);
    assert!(a.ui.popup.inline_controls());
    a.slider(at, true);
    assert!(a.ui.popup.dragging);
    assert_eq!(a.fake_level, Some((50, false)));
    a.ui.leave_controls();
    assert!(a.ui.popup.inline_controls());
    a.ui.popup.dragging = false;
    a.ui.leave_controls();
    assert!(!a.ui.popup.inline_controls());
    assert_eq!(a.current, id);
    a.ui.hide();
    a.device_card(&a.list[1].id.clone(), None);
    a.ui.paint(os::clock() + 610, true);
    a.ui.hover_controls(at);
    assert!(!a.ui.popup.inline_controls());
}
#[test]
fn volume_capsule_reuses_the_single_window_across_updates() {
    let mut preferences = Settings::default();
    preferences.island = true;
    let mut a = fixture(preferences, station_fixture());
    let id = a.current.clone();
    let h = a.ui.screen;
    a.device_card(&id, None);
    a.fake_level = Some((42, false));
    a.show_volume(false);
    assert!(matches!(
        a.ui.popup.content.as_ref().unwrap().panel,
        Panel::Device(Kind::Phones)
    ));
    a.fake_level = Some((55, false));
    a.show_volume(false);
    let now = os::clock();
    a.ui.paint(now + 650, true);
    assert_eq!(a.ui.screen, h);
    assert_eq!(
        a.ui.popup.content.as_ref().unwrap().panel,
        Panel::Island(Kind::Phones)
    );
    assert_eq!(a.ui.popup.hit_slider(91, 62, false), Some(0));
    assert_eq!(a.ui.popup.hit_slider(173, 62, false), Some(50));
    assert_eq!(a.ui.popup.hit_slider(255, 62, false), Some(100));
    assert_eq!(a.ui.popup.hit_slider(80, 17, false), None);
    let dpi = a.ui.popup.dpi as i32;
    let point = |x: i32| ((((62 * dpi + 95) / 96) << 16) | ((x * dpi + 95) / 96)) as LPARAM;
    a.slider(point(173), true);
    assert!(a.ui.popup.dragging);
    a.slider(point(275), false);
    assert_eq!(a.fake_level, Some((100, false)));
    a.ui.popup.dragging = false;
    a.fake_level = Some((100, true));
    a.show_volume(false);
    assert_eq!(a.ui.popup.content.as_ref().unwrap().level, a.fake_level);
    assert_eq!(a.ui.screen, h);
    a.ui.paint(now + 5300, true);
    assert!(a.ui.popup.content.is_none());
    a.settings.hud = false;
    a.fake_level = Some((0, true));
    a.show_volume(false);
    assert!(a.ui.popup.content.is_none());
    a.show_volume(true);
    assert!(matches!(
        a.ui.popup.content.as_ref().unwrap().panel,
        Panel::Island(_)
    ));
    assert_eq!(a.current, id);
}
#[test]
#[ignore = "only run the isolated executable beside a scratch preferences file"]
fn volume_style_restart() {
    let file = std::path::PathBuf::from(os::app_path("TrayPods.ini").unwrap());
    assert_eq!(file.parent().unwrap().file_name().unwrap(), "island-test");
    let phase = std::env::var("TRAYPODS_ISLAND_TEST").unwrap();
    let previous = Settings::load();
    let mut a = fixture(previous.clone(), station_fixture());
    let original = a.current.clone();
    let before = a.fake_level;
    let cmd = match phase.as_str() {
        "top" => {
            assert!(!previous.island);
            ui::HUD_ISLAND
        }
        "bottom" => {
            assert!(previous.island);
            ui::HUD_BOTTOM
        }
        "read" => {
            assert!(!previous.island);
            return;
        }
        _ => panic!("invalid phase"),
    };
    let mut expected = a.settings.clone();
    expected.island = cmd == ui::HUD_ISLAND;
    assert!(a.menu_action(cmd));
    assert_eq!(a.settings, expected);
    assert_eq!(Settings::load(), a.settings);
    assert_eq!(
        a.ui.popup.content.as_ref().unwrap().panel,
        if a.settings.island {
            Panel::Island(Kind::Phones)
        } else {
            Panel::Volume(Kind::Phones)
        }
    );
    assert_eq!(original, a.current);
    assert_eq!(before, a.fake_level);
    assert!(a.job.is_none() && a.pending.is_none());
    #[cfg(feature = "mini2")]
    assert!(a.mini.is_none());
    assert_eq!(unsafe { IsWindowVisible(a.ui.screen) }, 0);
}

#[test]
fn installed_looks_follow_the_card_and_both_volume_panels() {
    let mut ds = station_fixture();
    ds[0].name = "North Studio 4 USB".into();
    ds[0].kind = Kind::Speaker;
    ds[0].bluetooth = false;
    let mut settings = Settings::default();
    let model =
        crate::model_file::Model::parse(include_str!("../../examples/studio-4.traypods")).unwrap();
    settings.catalog = Box::leak(vec![model].into_boxed_slice());
    let mut app = fixture(settings, ds);
    let id = app.current.clone();
    app.settings.edit(&id).unwrap().finish = 1;
    let look = app.settings.look(&app.list[0]).unwrap();
    assert_eq!(look.index, 1);
    let choices = app.ui.verify_color_menu(&app.list, &app.settings);
    assert_eq!(
        choices[0].1,
        vec![
            ui::FIRST + ui::COLOR,
            ui::FIRST + ui::COLOR + 1,
            ui::FIRST + ui::COLOR + 2
        ]
    );
    for island in [false, true] {
        app.ui.hide();
        app.settings.island = island;
        app.show_volume(true);
        let card = app.ui.popup.content.as_ref().unwrap();
        assert!(card.panel.volume());
        assert_eq!(card.appearance, Appearance::Custom(look));
    }
    app.ui.hide();
    app.device_card(&id, None);
    let visible = app.ui.popup.content.as_ref().unwrap();
    assert_eq!(visible.appearance, Appearance::Custom(look));
    assert_eq!(app.current, id);
    assert!(app.pending.is_none() && app.job.is_none());
    assert_eq!(app.last_level, Some((42, false)));
}

#[test]
#[ignore = "run only in a dedicated model-check directory with example .traypods files"]
fn model_round_trip() {
    let file = std::path::PathBuf::from(os::app_path("TrayPods.ini").unwrap());
    assert_eq!(file.parent().unwrap().file_name().unwrap(), "model-check");
    let mut ds = station_fixture();
    ds[0].name = "North Arc One".into();
    let mut settings = Settings::load();
    settings.catalog = crate::catalog::startup();
    assert_eq!(settings.catalog.len(), 5);
    let mut app = fixture(settings, ds);
    let rows = app.ui.verify_color_menu(&app.list, &app.settings);
    let phase = std::env::var("TRAYPODS_ROUND_TRIP").unwrap();
    let first = app.current.clone();
    if phase == "choose" {
        assert!(!file.exists());
        assert_eq!(app.settings.look(&app.list[0]).unwrap().index, 0);
        assert!(app.menu_action(rows[0].1[2]));
        let card = app.ui.popup.content.as_ref().unwrap();
        assert_eq!(card.appearance, app.appearance(&app.list[0]));
        assert_eq!(app.current, first);
        assert!(app.pending.is_none() && app.job.is_none());
        assert_eq!(app.last_level, Some((42, false)));
    }
    assert!(file.is_file());
    assert_eq!(app.settings.look(&app.list[0]).unwrap().index, 2);
    assert_eq!(
        app.settings.look(&app.list[0]).unwrap().model.finishes[2].label,
        "Морской синий"
    );
    assert_eq!(app.current, first);
}
