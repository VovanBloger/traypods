//! Exercise only our own window, menus and synthetic devices.
use super::*;
#[path = "language_menu_tests.rs"]
mod languages;
#[cfg(feature = "airpods-controls")]
#[path = "listening_menu_tests.rs"]
mod listening_cases;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS, GR_USEROBJECTS,
};

fn endpoints(theme: Theme) -> (Settings, Vec<Device>) {
    let mut s = Settings::default();
    s.automatic = false;
    s.style.theme = theme;
    let mut devices = Vec::new();
    for (n, (kind, name)) in [
        (Kind::Phones, "Vault White"),
        (Kind::Mini, "Станция Мини 2"),
        (Kind::Tower, "Станция Макс"),
        (Kind::Max, "AirPods Max"),
        (Kind::Speaker, "Тест A & B"),
    ]
    .into_iter()
    .enumerate()
    {
        devices.push(Device {
            id: {
                #[cfg(not(feature = "mini2"))]
                let id = format!("{{0.0.0.00000000}}.{{aaaaaaaa-bbbb-cccc-dddd-{n:012}}}");
                #[cfg(feature = "mini2")]
                let id = if kind == Kind::Mini {
                    crate::audio::mini_id().into()
                } else {
                    format!("{{0.0.0.00000000}}.{{aaaaaaaa-bbbb-cccc-dddd-{n:012}}}")
                };
                id
            },
            name: name.into(),
            kind,
            active: n != 3,
            bluetooth: n > 0 && n < 4,
            auxiliary: n == 4,
            apple: (n == 3).then_some(0x200a),
            battery: None,
        });
    }
    s.discover(&devices);
    (s, devices)
}
fn fixture(ui: &Ui, theme: Theme, dpi: u32) -> Prepared {
    fixture_at(ui, theme, dpi, false)
}
fn fixture_at(ui: &Ui, theme: Theme, dpi: u32, island: bool) -> Prepared {
    let (mut s, devices) = endpoints(theme);
    s.island = island;
    let raw = ui
        .build_menu(
            &devices,
            &s,
            &devices[0].id,
            |d| {
                (
                    (d.kind == Kind::Max).then_some(Charge::Estimate(90, None)),
                    s.product_appearance(d),
                )
            },
            true,
            None,
        )
        .unwrap();
    Prepared::new(raw, theme.resolve(theme::windows_light), dpi, px(dpi, 1280)).unwrap()
}
fn title(r: &Row) -> String {
    String::from_utf16_lossy(&r.text[..r.title_len])
}
fn submenu(menu: &Prepared, parent: HMENU, name: &str) -> HMENU {
    let row = menu
        .style
        .as_ref()
        .unwrap()
        .rows
        .iter()
        .find(|r| r.menu == parent && title(r).starts_with(name))
        .unwrap();
    let sub = unsafe { GetSubMenu(parent, row.index as i32) };
    assert!(!sub.is_null());
    sub
}

fn export(name: &str, w: i32, h: i32, pixels: &[u32]) {
    let Some(dir) = std::env::var_os("TRAYPODS_PREVIEW") else {
        return;
    };
    let mut file = b"BM".to_vec();
    for v in [
        54 + w * h * 4,
        0,
        54,
        40,
        w,
        -h,
        0x200001,
        0,
        w * h * 4,
        0,
        0,
        0,
        0,
    ] {
        file.extend(v.to_le_bytes())
    }
    for p in pixels {
        file.extend((p | 0xff000000).to_le_bytes())
    }
    std::fs::write(
        std::path::PathBuf::from(dir).join(format!("{name}.bmp")),
        file,
    )
    .unwrap()
}

unsafe fn render(ui: &Ui, menu: &Prepared, level: HMENU, hot: &str, name: Option<&str>) {
    let style = menu.style.as_ref().unwrap();
    let rows: Vec<_> = style.rows.iter().filter(|r| r.menu == level).collect();
    assert_eq!(GetMenuItemCount(level), rows.len() as i32);
    let w = rows[0].width;
    let h = rows.iter().map(|r| r.height).sum();
    let mut meta = MENUINFO::default();
    meta.cbSize = bytes::<MENUINFO>();
    meta.fMask = MIM_BACKGROUND;
    assert_ne!(GetMenuInfo(level, &mut meta), 0);
    assert_eq!(meta.hbrBack, style.background);
    let mut y = 0;
    let pix = Canvas::sample_dc(w, h, |dc| {
        for r in rows {
            let mut info = MENUITEMINFOW::default();
            info.cbSize = bytes::<MENUITEMINFOW>();
            info.fMask = MIIM_FTYPE | MIIM_DATA | MIIM_STATE;
            assert_ne!(GetMenuItemInfoW(level, r.index, 1, &mut info), 0);
            assert_eq!(info.dwItemData, r.data());
            assert_ne!(info.fType & MFT_OWNERDRAW, 0);
            assert_eq!(r.reader.pszWText, r.text.as_ptr() as *mut u16);
            let mut m = MEASUREITEMSTRUCT::default();
            m.CtlType = ODT_MENU;
            m.itemData = info.dwItemData;
            assert_eq!(
                SendMessageW(ui.host, WM_MEASUREITEM, 0, &mut m as *mut _ as isize),
                1
            );
            assert_eq!(m.itemWidth, w as u32);
            assert_eq!(m.itemHeight, r.height as u32);
            let mut d = DRAWITEMSTRUCT::default();
            d.CtlType = ODT_MENU;
            d.hwndItem = level as HWND;
            d.hDC = dc;
            d.itemData = m.itemData;
            d.rcItem = RECT {
                left: 0,
                right: w,
                top: y,
                bottom: y + r.height,
            };
            if info.fState & MFS_CHECKED != 0 {
                d.itemState |= ODS_CHECKED;
            }
            if info.fState & MFS_DISABLED != 0 {
                d.itemState |= ODS_DISABLED;
            }
            if !hot.is_empty() && title(r).starts_with(hot) {
                d.itemState |= ODS_SELECTED;
            }
            let saved = SaveDC(dc);
            assert_eq!(
                SendMessageW(ui.host, WM_DRAWITEM, 0, &mut d as *mut _ as isize),
                1
            );
            RestoreDC(dc, saved);
            y += r.height;
        }
    });
    assert_eq!(y, h);
    let bg = mix(style.colors.top, style.colors.bottom, 0.5);
    assert_eq!(pix[0] & 0xffffff, bg);
    assert!(pix.iter().filter(|v| **v & 0xffffff != bg).count() > 100);
    if let Some(n) = name {
        export(n, w, h, &pix)
    }
}

#[test]
fn startup_checkmark_tracks_the_shortcut_independently_of_updates_and_devices() {
    use crate::startup::State;
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    for (theme, dpi) in [(Theme::Dark, 96), (Theme::Light, 144)] {
        for state in [State::Off, State::On, State::Conflict, State::Unavailable] {
            ui.startup = state;
            let menu = fixture(&ui, theme, dpi);
            let prefs = submenu(&menu, menu.root(), "Настройки");
            let updates = submenu(&menu, prefs, "Обновления  ·  Автопроверка вкл.");
            unsafe {
                let status = GetMenuState(prefs, STARTUP, MF_BYCOMMAND);
                assert_ne!(status, u32::MAX);
                assert_eq!(status & MF_CHECKED != 0, state == State::On);
                assert_eq!(GetMenuState(prefs, AUTO, MF_BYCOMMAND) & MF_CHECKED, 0);
                assert_ne!(
                    GetMenuState(updates, UPDATE_AUTO, MF_BYCOMMAND) & MF_CHECKED,
                    0
                );
            }
        }
    }
}

#[test]
fn updates_offer_one_action_and_disable_busy_items() {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    let version = crate::update::Version::parse("0.1.11").unwrap();
    for theme in [Theme::Dark, Theme::Light] {
        for state in [View::Checking, View::Available(version), View::Downloading] {
            ui.release = state;
            let menu = fixture(&ui, theme, 120);
            let root = menu.root();
            let prefs = submenu(&menu, root, "Настройки");
            let update = submenu(&menu, prefs, "Обновления  ·  Автопроверка вкл.");
            let offer: Vec<_> = menu
                .style
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .filter(|row| {
                    row.menu == root
                        && unsafe { GetMenuItemID(root, row.index as i32) } == UPDATE_INSTALL
                })
                .collect();
            let active = matches!(state, View::Available(_));
            assert_eq!(
                unsafe { GetMenuState(update, UPDATE_CHECK, MF_BYCOMMAND) } & MF_GRAYED == 0,
                active
            );
            if state == View::Checking {
                assert!(offer.is_empty());
            } else {
                assert_eq!(offer.len(), 1);
                assert_eq!(
                    unsafe { GetMenuState(root, UPDATE_INSTALL, MF_BYCOMMAND) } & MF_GRAYED == 0,
                    active
                );
                assert_eq!(
                    title(offer[0]),
                    if active {
                        "Обновить до 0.1.11"
                    } else {
                        "Загружаю обновление…"
                    }
                );
                assert_ne!(offer[0].symbol, 0);
            }
        }
    }
}
#[test]
fn device_options_are_separate_from_global_settings_and_exit_is_text_only() {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    let menu = fixture(&ui, Theme::Dark, 96);
    let tree = &menu.native;
    let root = menu.root();
    let others = submenu(&menu, root, "Другие выходы");
    let prefs = submenu(&menu, root, "Настройки");
    let volume = submenu(&menu, prefs, "Громкость");
    let style = menu.style.as_ref().unwrap();
    let general: Vec<_> = style
        .rows
        .iter()
        .filter(|r| r.menu == prefs)
        .map(title)
        .collect();
    assert_eq!(
        general.len(),
        12 + usize::from(cfg!(feature = "airpods-bridge"))
    );
    #[cfg(feature = "airpods-bridge")]
    assert_eq!(general[7], "Мастер AirPods · Экспериментально…");
    assert_eq!(
        &general[..5],
        [
            "Переключение выходов",
            "Громкость",
            "",
            "Карточка",
            "Автовыбор устройств"
        ]
    );
    assert!(general[5].starts_with("Поиск AirPods и Beats"));
    assert_eq!(general[6], "Обновить поиск AirPods и Beats");
    assert_eq!(
        &general[7 + usize::from(cfg!(feature = "airpods-bridge"))..],
        [
            "",
            "Запускать вместе с Windows",
            "Папка приложения",
            "Обновления  ·  Автопроверка вкл.",
            "Язык / Language"
        ]
    );
    unsafe {
        assert_eq!(
            GetMenuItemID(prefs, 8 + i32::from(cfg!(feature = "airpods-bridge"))),
            STARTUP
        );
        assert_eq!(GetMenuState(prefs, STARTUP, MF_BYCOMMAND) & MF_CHECKED, 0);
    }
    let folder = submenu(&menu, prefs, "Папка приложения");
    let updates = submenu(&menu, prefs, "Обновления  ·  Автопроверка вкл.");
    unsafe {
        assert_eq!(GetMenuItemCount(folder), 2);
        assert_eq!(GetMenuItemID(folder, 0), OPEN_FOLDER);
        assert_eq!(GetMenuItemID(folder, 1), MOVE_FOLDER);
        assert_eq!(GetMenuItemID(updates, 0), UPDATE_VERSION);
        assert_eq!(GetMenuItemID(updates, 1), UPDATE_CHECK);
        assert_eq!(GetMenuItemID(updates, 2), UPDATE_AUTO);
        assert_ne!(
            GetMenuState(updates, UPDATE_AUTO, MF_BYCOMMAND) & MF_CHECKED,
            0
        );
        assert_eq!(GetMenuState(root, UPDATE_INSTALL, MF_BYCOMMAND), u32::MAX);
    }
    let root_rows: Vec<_> = style.rows.iter().filter(|r| r.menu == root).collect();
    assert!(!root_rows
        .iter()
        .any(|r| title(r) == "Громкость" || title(r) == "Выйти"));
    let exit = root_rows.last().unwrap();
    assert_eq!(title(exit), "Закрыть приложение");
    assert!(exit.bitmap.is_null() && exit.symbol == 0 && !exit.branch);
    unsafe {
        assert_eq!(GetMenuItemID(root, exit.index as i32), EXIT);
        assert_eq!(GetMenuItemID(volume, 0), SHOW);
        assert_eq!(GetMenuItemID(volume, 1), EDIT_VOLUME);
        assert_eq!(GetMenuItemID(volume, 2), HUD);
        assert_eq!(GetMenuState(volume, SHOW, MF_BYCOMMAND) & MF_GRAYED, 0);
        assert_ne!(GetMenuState(volume, HUD, MF_BYCOMMAND) & MF_CHECKED, 0);
        assert_eq!(GetMenuItemID(volume, 4), HUD_BOTTOM);
        assert_eq!(GetMenuItemID(volume, 5), HUD_ISLAND);
        assert_ne!(
            GetMenuState(volume, HUD_BOTTOM, MF_BYCOMMAND) & MF_CHECKED,
            0
        );
        assert_eq!(
            GetMenuState(volume, HUD_ISLAND, MF_BYCOMMAND) & MF_CHECKED,
            0
        );
    }
    assert_eq!(tree.devices.len(), 5);
    for i in 0..5 {
        let (source, pos) = if i == 4 { (others, 0) } else { (root, i) };
        let cmd = FIRST + i as u32 * ACTIONS;
        let options = tree.options_for(source, pos).unwrap();
        assert_eq!(options, tree.devices[i].options.0);
        assert!(style
            .rows
            .iter()
            .any(|r| r.menu == options && title(r) == "Показать карточку"));
        assert!(unsafe { GetMenuState(root, cmd + 4, MF_BYCOMMAND) == u32::MAX });
        unsafe {
            assert_eq!(GetMenuItemID(source, pos as i32), cmd);
            for (idx, offset) in [4, 1, 3].into_iter().enumerate() {
                assert_eq!(GetMenuItemID(options, idx as i32), cmd + offset);
            }
            if !matches!(i, 1 | 2) {
                assert_eq!(GetMenuItemCount(options), 3);
            }
        }
        assert!(tree.options_for(options, 0).is_none());
    }
    for i in 4..root_rows.len() {
        assert!(tree.options_for(root, i).is_none());
    }
    assert!(tree.options_for(null_mut(), 0).is_none());
    assert!(tree.options_for(root, usize::MAX).is_none());
    assert!(tree.options_for(others, 1).is_none());
    assert!(tree.options_for(prefs, 0).is_none());
}

#[test]
fn draw_every_level_in_both_themes_and_with_scaling() {
    let mut ui = Ui::new().unwrap();
    ui.registered.push(BIND); // simulate a reserved shortcut; no RegisterHotKey
    for theme in Theme::ALL {
        for dpi in [96, 144, 192] {
            let menu = fixture(&ui, theme, dpi);
            let root = menu.root();
            menu.with_owner(ui.host, || unsafe {
                for r in &menu.style.as_ref().unwrap().rows {
                    if r.index == 0 {
                        render(&ui, &menu, r.menu, "Карточка", None)
                    }
                }
                let selected = SendMessageW(ui.host, WM_MENUCHAR, 'н' as usize, root as isize);
                assert_eq!(selected >> 16, MNC_SELECT as isize);
                let preferences = submenu(&menu, root, "Настройки");
                let card = submenu(&menu, preferences, "Карточка");
                assert_eq!(GetMenuItemID(card, 5), REPLAY);
                assert_eq!(GetMenuState(card, REPLAY, MF_BYCOMMAND) & MF_GRAYED, 0);
                let station = menu.native.options_for(root, 1).unwrap();
                let max = menu.native.options_for(root, 2).unwrap();
                #[cfg(not(feature = "mini2"))]
                for (menu, n) in [(station, 1u32), (max, 2)] {
                    assert_eq!(GetMenuItemCount(menu), 8);
                    for cmd in [24, 25] {
                        assert_eq!(GetMenuState(menu, cmd, MF_BYCOMMAND), u32::MAX);
                    }
                    let key = FIRST + ACTIONS * n;
                    for (i, cmd) in [
                        (0, key + 4),
                        (1, key + 1),
                        (2, key + 3),
                        (4, key + COLOR),
                        (7, key + COLOR + 3),
                    ] {
                        assert_eq!(GetMenuItemID(menu, i), cmd);
                    }
                }
                #[cfg(feature = "mini2")]
                for (pos, cmd) in [(3, MINI_START), (4, MINI_BUFFER)] {
                    assert_eq!(GetMenuItemID(station, pos), cmd);
                    assert_ne!(GetMenuState(station, cmd, MF_BYCOMMAND) & MF_CHECKED, 0);
                    assert_eq!(GetMenuState(max, cmd, MF_BYCOMMAND), u32::MAX);
                }
                let cycle = submenu(&menu, preferences, "Переключение выходов");
                assert_eq!(GetMenuItemID(cycle, 0), EDIT_CYCLE);
                assert_eq!(GetMenuItemCount(cycle), 7);
                for n in 0..5 {
                    let key = FIRST + ACTIONS * n;
                    let action = GetMenuItemID(cycle, n as i32 + 2);
                    assert_eq!(action, key + 2);
                    let state = GetMenuState(cycle, action, MF_BYCOMMAND);
                    assert_eq!(state & MF_CHECKED != 0, n < 4);
                    assert_eq!(state & (MF_DISABLED | MF_GRAYED), 0);
                }
                assert_eq!(GetMenuItemID(root, 1), FIRST + ACTIONS);
                assert_eq!(GetMenuItemID(root, 2), FIRST + ACTIONS * 2);
                assert_eq!(GetSubMenu(root, (selected & 0xffff) as i32), preferences);
                let themes = submenu(&menu, card, "Тема");
                for (n, c) in Theme::ALL.into_iter().enumerate() {
                    assert_eq!(GetMenuItemID(themes, n as i32), CARD_THEME + n as u32);
                    assert_eq!(
                        GetMenuState(themes, n as u32, MF_BYPOSITION) & MF_CHECKED != 0,
                        c == theme
                    );
                }
                assert_eq!(GetMenuItemID(root, 0), FIRST);
                assert_ne!(GetMenuState(root, FIRST, MF_BYCOMMAND) & MF_CHECKED, 0);
                assert_eq!(GetMenuItemID(root, GetMenuItemCount(root) - 1), EXIT);
            });
            assert_eq!(unsafe { GetWindowLongPtrW(ui.host, GWLP_USERDATA) }, 0);
        }
    }
    ui.registered.clear();
}
#[test]
#[ignore = "write native owner-draw samples to TRAYPODS_PREVIEW and check resource counts in a dedicated test process"]
fn review_menu() {
    let mut ui = Ui::new().unwrap();
    ui.registered.push(BIND);
    let stats = || unsafe {
        (
            GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS),
            GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS),
        )
    };
    let mut baseline = (0, 0);
    for n in 0..104 {
        if n == 4 {
            baseline = stats();
        }
        let theme = if n % 2 == 0 {
            Theme::Dark
        } else {
            Theme::Light
        };
        ui.startup = crate::startup::State::On;
        ui.release = View::Available(crate::update::Version::parse("0.1.13").unwrap());
        let menu = fixture_at(&ui, theme, 96, true);
        let root = menu.root();
        menu.with_owner(ui.host, || unsafe {
            let opts = submenu(&menu, root, "Настройки");
            let card = submenu(&menu, opts, "Карточка");
            let themes = submenu(&menu, card, "Тема");
            for (level, hot, id) in [
                (root, "Настройки", "menu"),
                (card, "Тема", "card"),
                (themes, "", "themes"),
                (submenu(&menu, opts, "Переключение выходов"), "", "cycle"),
                (menu.native.options_for(root, 2).unwrap(), "", "max-colors"),
                (opts, "Папка приложения", "prefs"),
                (
                    submenu(&menu, opts, "Папка приложения"),
                    "Перенести",
                    "folder",
                ),
                (
                    submenu(&menu, opts, "Обновления  ·  Автопроверка вкл."),
                    "Проверить сейчас",
                    "updates",
                ),
                (root, "Обновить до", "offer"),
                (menu.native.options_for(root, 1).unwrap(), "", "mini-prefs"),
                (
                    menu.native.options_for(root, 3).unwrap(),
                    "",
                    "phones-prefs",
                ),
                (submenu(&menu, opts, "Громкость"), "", "volume-menu"),
            ] {
                let file = format!("{id}-{}", theme.token());
                render(&ui, &menu, level, hot, (n < 2).then_some(file.as_str()));
            }
        });
    }
    ui.registered.clear();
    let end = stats();
    println!("GDI/USER before={baseline:?} after={end:?}");
    assert!(end.0 <= baseline.0 && end.1 <= baseline.1);
}

// Capture the actual Win32 menu at 200% with reproducible, synthetic endpoints.
// The website can switch the highlighted row without querying the visitor's PC.
#[test]
#[cfg(not(feature = "mini2"))]
#[ignore = "export menu examples to TRAYPODS_PREVIEW"]
fn gallery() {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    ui.registered.push(BIND);
    for theme in [Theme::Light, Theme::Dark] {
        let (settings, mut devices) = endpoints(theme);
        devices[3].active = true;
        for (index, slug) in ["vault", "mini", "tower", "max"].iter().enumerate() {
            let raw = ui
                .build_menu(
                    &devices,
                    &settings,
                    &devices[index].id,
                    |d| {
                        (
                            (d.kind == Kind::Max).then_some(Charge::Estimate(80, None)),
                            settings.product_appearance(d),
                        )
                    },
                    true,
                    None,
                )
                .unwrap();
            let menu = Prepared::new(raw, theme.resolve(theme::windows_light), 192, px(192, 1280))
                .unwrap();
            let name = format!("tray-{slug}-{}", theme.token());
            menu.with_owner(ui.host, || unsafe {
                render(&ui, &menu, menu.root(), "", Some(&name));
            });
        }
    }
    ui.registered.clear();
}

#[test]
fn cascade_spacing_and_monitor_edges() {
    let rect = |left, right| RECT {
        left,
        right,
        top: 10,
        bottom: 460,
    };
    for dpi in [96, 120, 144, 168, 192, 240, 288, 336] {
        let p = |x| px(dpi, x);
        let work = rect(-p(1920), 0);
        let gap = p(4);
        let w = p(269);
        let parent = rect(-p(1260), -p(900));
        assert_eq!(
            frame::offset(parent, work, parent.right - p(6), w, gap),
            parent.right + gap
        );
        assert_eq!(
            frame::offset(parent, work, parent.left - w + p(6), w, gap),
            parent.left - w - gap
        );
        let edge = rect(-p(380), -p(20));
        assert_eq!(
            frame::offset(edge, work, edge.right - p(6), w, gap),
            edge.left - w - gap
        );
        let tiny = rect(-w - p(20) - 2, 0);
        let p2 = rect(tiny.left, tiny.left + p(20));
        assert_eq!(frame::offset(p2, tiny, p2.right - 2, w, gap), -w);
        assert_eq!(
            frame::offset(parent, parent, parent.left + 5, w, gap),
            parent.left + 5
        );
    }
}

#[path = "cascade_tests.rs"]
mod cascade;

#[test]
fn only_the_gap_between_touching_rows_is_guarded() {
    let a = RECT {
        left: -380,
        top: 10,
        right: -80,
        bottom: 310,
    };
    let b = RECT {
        left: -76,
        top: 210,
        right: 82,
        bottom: 450,
    };
    for (x, y, want) in [
        (-81, 250, false),
        (-80, 210, true),
        (-77, 309, true),
        (-76, 300, false),
        (-78, 209, false),
        (-78, 310, false),
    ] {
        assert_eq!(frame::between(a, b, POINT { x, y }, 4), want);
        assert_eq!(frame::between(b, a, POINT { x, y }, 4), want);
    }
    assert!(!frame::between(a, b, POINT { x: -79, y: 280 }, 3));
}

// Exercise the real Win32 menu manager without touching the user's desktop,
// input, audio or notification area. This is a separate, never activated desktop.
#[test]
#[ignore = "needs permission to create a private Win32 desktop"]
fn popup_manager() {
    use core::cell::RefCell;
    use windows_sys::Win32::System::{StationsAndDesktops::*, Threading::GetCurrentThreadId};
    std::thread_local! {
        static SNAPSHOT: RefCell<Option<(i32, i32, Vec<u32>)>> = const { RefCell::new(None) };
    }
    unsafe extern "system" fn inspect(menu: HWND, _: LPARAM) -> i32 {
        let mut class = [0u16; 32];
        let mut r = RECT::default();
        if GetClassNameW(menu, class.as_mut_ptr(), class.len() as i32) != 6
            || &class[..6] != [35,51,50,55,54,56] // #32768, Win32 popup menu
            || IsWindowVisible(menu) == 0 || GetWindowRect(menu, &mut r) == 0
        {
            return 1;
        }
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if !(1..=3000).contains(&w) || !(1..=4000).contains(&h) {
            return 1;
        }
        let pixels = Canvas::sample_dc(w, h, |dc| {
            SendMessageW(
                menu,
                WM_PRINT,
                dc as usize,
                (PRF_NONCLIENT | PRF_CLIENT | PRF_ERASEBKGND) as isize,
            );
        });
        SNAPSHOT.replace(Some((w, h, pixels)));
        0
    }
    unsafe extern "system" fn finish(host: HWND, _: u32, id: usize, _: u32) {
        KillTimer(host, id);
        EnumThreadWindows(GetCurrentThreadId(), Some(inspect), 0);
        EndMenu();
    }
    unsafe {
        let id = wide(&format!(
            "TrayPodsMenuTest-{}-{}",
            std::process::id(),
            os::clock()
        ));
        let desktop = CreateDesktopW(
            id.as_ptr(),
            null(),
            null(),
            0,
            DESKTOP_CREATEWINDOW
                | DESKTOP_CREATEMENU
                | DESKTOP_READOBJECTS
                | DESKTOP_WRITEOBJECTS
                | DESKTOP_HOOKCONTROL,
            null(),
        );
        assert!(
            !desktop.is_null(),
            "CreateDesktopW failed: {}",
            GetLastError()
        );
        let handle = desktop as usize;
        let result = std::thread::spawn(move || {
            assert_ne!(
                SetThreadDesktop(handle as HDESK),
                0,
                "SetThreadDesktop failed: {}",
                GetLastError()
            );
            let mut ui = Ui::new().unwrap();
            ui.offscreen = true;
            ui.registered.push(BIND);
            for theme in [Theme::Dark, Theme::Light] {
                let menu = fixture(&ui, theme, 96);
                assert_ne!(SetTimer(ui.host, 881, 180, Some(finish)), 0);
                let command = menu.track(ui.host, POINT { x: 540, y: 540 });
                KillTimer(ui.host, 881);
                assert_eq!(command, 0);
                let (w, h, pixels) = SNAPSHOT.take().expect("menu window should have opened");
                println!("actual popup {} {w}x{h}", theme.token());
                export(&format!("native-{}", theme.token()), w, h, &pixels);
                let style = menu.style.as_ref().unwrap();
                let bg = mix(style.colors.top, style.colors.bottom, 0.5);
                let fills = pixels.iter().filter(|p| **p & 0xffffff == bg).count();
                assert!(
                    fills > pixels.len() / 2 && fills < pixels.len() - 500,
                    "{fills} background pixels"
                );
                assert_eq!(GetWindowLongPtrW(ui.host, GWLP_USERDATA), 0);
                cascade::verify_tray_position(&ui, theme);
                cascade::verify(&ui, theme);
                #[cfg(feature = "airpods-controls")]
                cascade::verify_listening(&ui, theme);
            }
            ui.registered.clear();
        })
        .join();
        assert_ne!(CloseDesktop(desktop), 0);
        result.unwrap();
    }
}

#[test]
fn saved_island_position_only_checks_one_volume_row() {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    for theme in [Theme::Light, Theme::Dark] {
        let (mut prefs, devs) = endpoints(theme);
        prefs.island = true;
        let raw = ui
            .build_menu(
                &devs,
                &prefs,
                &devs[0].id,
                |d| (None, prefs.product_appearance(d)),
                true,
                None,
            )
            .unwrap();
        let menu =
            Prepared::new(raw, theme.resolve(theme::windows_light), 144, px(144, 1280)).unwrap();
        let opts = submenu(&menu, menu.root(), "Настройки");
        let volume = submenu(&menu, opts, "Громкость");
        unsafe {
            assert_eq!(
                GetMenuState(volume, HUD_BOTTOM, MF_BYCOMMAND) & MF_CHECKED,
                0
            );
            assert_ne!(
                GetMenuState(volume, HUD_ISLAND, MF_BYCOMMAND) & MF_CHECKED,
                0
            );
        }
        menu.with_owner(ui.host, || unsafe {
            render(&ui, &menu, volume, "", None);
        });
    }
}
