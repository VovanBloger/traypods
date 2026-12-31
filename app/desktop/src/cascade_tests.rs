//! Run only on the private desktop in popup_manager. Messages go to our
//! synthetic fixture's window, never to the user's active application.
use super::*;
use std::cell::RefCell;
use windows_sys::Win32::Graphics::Dwm::*;

struct Level {
    id: HMENU,
    bounds: RECT,
    hit: i32,
    corner: u32,
    nc: u32,
    region: bool,
    pixels: Vec<u32>,
}
std::thread_local! {
    static MENUS:RefCell<Vec<HMENU>>=const{RefCell::new(Vec::new())};
    static SHOTS:RefCell<Vec<Level>>=const{RefCell::new(Vec::new())};
    static FIRST_OPEN:RefCell<Option<Level>>=const{RefCell::new(None)};
    static REPORT: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

// Exercise the installed MSGF_MENU filter on the isolated desktop. The MSG
// carries the real menu item's screen coordinates, without moving the mouse.
unsafe fn filtered(host: HWND, point: POINT, message: u32) -> bool {
    let m = MSG {
        hwnd: host,
        message,
        pt: point,
        ..Default::default()
    };
    CallMsgFilterW(&m, MSGF_MENU as i32) != 0
}

unsafe fn center(menu: HMENU, pos: u32) -> POINT {
    let mut r = RECT::default();
    GetMenuItemRect(frame::window(menu), menu, pos, &mut r);
    POINT {
        x: (r.left + r.right) / 2,
        y: (r.top + r.bottom) / 2,
    }
}
unsafe extern "system" fn edit(host: HWND, _: u32, id: usize, _: u32) {
    KillTimer(host, id);
    let key = |k: u16| {
        PostMessageW(host, WM_KEYDOWN, k as usize, 0);
    };
    let menus = MENUS.with_borrow(|v| v.clone());
    let sizes = menus.len() == 4;
    let last = menus[menus.len() - 1];
    let report = |v: bool| REPORT.with_borrow_mut(|r| r.push(v));
    match id {
        930 => {
            let menu = &*(GetWindowLongPtrW(host, GWLP_USERDATA) as *const Prepared);
            let a = center(menus[0], 0);
            let b = center(menus[0], 1);
            filtered(host, a, WM_LBUTTONDOWN);
            filtered(host, b, WM_LBUTTONUP);
            report(menu.input.validate(FIRST + ACTIONS) == 0);
            filtered(host, a, WM_LBUTTONDOWN);
            filtered(host, a, WM_LBUTTONUP);
            report(menu.input.validate(FIRST) == FIRST);
            report(menu.input.validate(FIRST + ACTIONS) == 0);
            for _ in 0..7 {
                key(VK_DOWN);
            }
            key(VK_RIGHT);
        }
        931 => {
            if sizes {
                key(VK_DOWN);
                key(VK_DOWN);
                key(VK_RIGHT);
                key(VK_DOWN);
            }
            key(VK_RIGHT);
        }
        932 => {
            let layers: Vec<_> = menus.iter().filter_map(|&m| capture(m)).collect();
            for pair in layers.windows(2) {
                let (a, b) = (pair[0].bounds, pair[1].bounds);
                let p = POINT {
                    x: (a.left + b.right) / 2,
                    y: (a.top.max(b.top) + a.bottom.min(b.bottom)) / 2,
                };
                report(filtered(host, p, WM_MOUSEMOVE));
            }
            SHOTS.replace(layers);
            if !sizes {
                for pos in [3, 4] {
                    let p = center(last, pos);
                    report(filtered(host, p, WM_LBUTTONDOWN));
                    report(filtered(host, p, WM_LBUTTONUP));
                    report(GetMenuState(last, pos, MF_BYPOSITION) & MF_CHECKED == 0);
                }
                report(GetMenuState(menus[0], CYCLE, MF_BYCOMMAND) & MFS_DISABLED != 0);
                FIRST_OPEN.replace(capture(last));
                key(VK_DOWN);
                key(VK_SPACE);
            } else {
                let p = center(last, 1);
                report(!filtered(host, p, WM_LBUTTONDOWN));
                report(!filtered(host, p, WM_LBUTTONUP));
                let menu = &*(GetWindowLongPtrW(host, GWLP_USERDATA) as *const Prepared);
                report(menu.input.validate(FIRST) == 0 && menu.input.validate(CYCLE) == 0);
            }
        }
        933 => {
            report(
                menus
                    .iter()
                    .all(|&id| IsWindowVisible(frame::window(id)) != 0),
            );
            if sizes {
                key(VK_DOWN);
                key(VK_RETURN);
            } else {
                report(GetMenuState(last, 2, MF_BYPOSITION) & MF_CHECKED == 0);
                key(VK_RETURN);
            }
        }
        934 if !sizes => {
            report(GetMenuState(last, 2, MF_BYPOSITION) & MF_CHECKED != 0);
            key(VK_ESCAPE);
            key(VK_ESCAPE);
            key(VK_ESCAPE);
        }
        _ => {
            EndMenu();
        }
    }
}
pub(super) unsafe fn verify_tray_position(ui: &Ui, theme: Theme) {
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    if sw < 1560 {
        return;
    }
    for sizes in [true, false] {
        let menu = fixture(ui, theme, 96);
        let root = menu.root();
        let prefs = submenu(&menu, root, "Настройки");
        let ids = if sizes {
            let card = submenu(&menu, prefs, "Карточка");
            vec![root, prefs, card, submenu(&menu, card, "Размер")]
        } else {
            vec![root, prefs, menu.native.cycle]
        };
        MENUS.replace(ids.clone());
        SHOTS.take();
        FIRST_OPEN.take();
        REPORT.take();
        for (timer, ms) in [
            (930, 105),
            (931, 245),
            (932, 525),
            (933, 795),
            (934, 960),
            (935, 2100),
        ] {
            assert_ne!(SetTimer(ui.host, timer, ms, Some(edit)), 0);
        }
        // The tray icon is 320px from the right edge. A single submenu
        // fits to the right, but its descendants would cover the root.
        let cmd = menu.track(
            ui.host,
            POINT {
                x: sw - 320,
                y: sh - 152,
            },
        );
        for timer in 930..=935 {
            KillTimer(ui.host, timer);
        }
        let shots = SHOTS.take();
        let report = REPORT.take();
        println!(
            "tray position {} sizes={sizes} cmd={cmd} checks={report:?}",
            theme.token()
        );
        assert_eq!(shots.len(), ids.len());
        for pair in shots.windows(2) {
            assert_eq!(pair[0].bounds.left - pair[1].bounds.right, 4);
        }
        assert!(report.iter().all(|v| *v));
        if sizes {
            assert_eq!(report.len(), 10);
            assert_eq!(cmd, CARD_SIZE + 1);
        } else {
            assert_eq!(report.len(), 15);
            assert_eq!(cmd, 0);
            let (original, devices) = endpoints(theme);
            let changed = menu.cycle_changes(&devices, &original).unwrap();
            let mut expected = original.clone();
            for d in &devices[1..=2] {
                expected.edit(&d.id).unwrap().in_cycle = false;
            }
            assert_eq!(changed, expected);
            let screen = FIRST_OPEN.take().unwrap();
            let initial = shots.last().unwrap();
            assert!(initial.pixels != screen.pixels);
            let r = screen.bounds;
            export(
                &format!("checked-{}", theme.token()),
                r.right - r.left,
                r.bottom - r.top,
                &screen.pixels,
            );
        }
        assert_eq!(GetWindowLongPtrW(ui.host, GWLP_USERDATA), 0);
    }
}
unsafe fn capture(id: HMENU) -> Option<Level> {
    let hwnd = frame::window(id);
    let mut bounds = RECT::default();
    if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || GetWindowRect(hwnd, &mut bounds) == 0 {
        println!("not visible {id:?}");
        return None;
    }
    let (w, h) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    if !(10..=3200).contains(&w) || !(10..=3600).contains(&h) {
        return None;
    }
    let mut first = RECT::default();
    if GetMenuItemRect(hwnd, id, 0, &mut first) == 0 {
        println!("no rect {id:?} err {}", GetLastError());
        return None;
    }
    let point = POINT {
        x: (first.left + first.right) / 2,
        y: (first.top + first.bottom) / 2,
    };
    let hit = MenuItemFromPoint(hwnd, id, point);
    let attr = |a| {
        let mut n = 0u32;
        DwmGetWindowAttribute(hwnd, a as u32, (&mut n as *mut u32).cast(), 4);
        n
    };
    let corner = attr(DWMWA_WINDOW_CORNER_PREFERENCE);
    let nc = attr(DWMWA_NCRENDERING_ENABLED);
    let region = GetWindowRgnBox(hwnd, &mut RECT::default()) == COMPLEXREGION;
    // WM_PRINT can omit cached items even when they are visible. Read only the
    // actual surface of this fixture's own menu on the private desktop.
    let source = GetWindowDC(hwnd);
    if source.is_null() {
        return None;
    }
    let mut copied = 0;
    let pixels = Canvas::sample_dc(w, h, |dc| {
        copied = BitBlt(dc, 0, 0, w, h, source, 0, 0, SRCCOPY);
    });
    ReleaseDC(hwnd, source);
    if copied == 0 {
        return None;
    }
    Some(Level {
        id,
        bounds,
        hit,
        corner,
        nc,
        region,
        pixels,
    })
}
unsafe extern "system" fn step(host: HWND, _: u32, id: usize, _: u32) {
    KillTimer(host, id);
    let key = |v: u16| {
        PostMessageW(host, WM_KEYDOWN, v as usize, 0);
    };
    match id {
        901 => {
            for _ in 0..7 {
                key(VK_DOWN)
            }
            key(VK_RIGHT);
        }
        902 => {
            if MENUS.with_borrow(|ids| ids.len() == 4) {
                // Skip output switching and volume to reach the card.
                for _ in 0..2 {
                    key(VK_DOWN)
                }
                key(VK_RIGHT);
            }
            key(VK_RIGHT);
        }
        903 => {
            MENUS.with_borrow(|ids| {
                FIRST_OPEN.replace(capture(ids[ids.len() - 1]));
            });
            // Cache hit on the last level. USER32 may skip WM_MEASUREITEM.
            key(VK_LEFT);
        }
        906 => key(VK_RIGHT),
        904 => {
            let ids = MENUS.take();
            let shots = ids
                .into_iter()
                .filter_map(|m| capture(m))
                .collect::<Vec<_>>();
            SHOTS.replace(shots);
            // The last cycle entry is a persistent checkbox. Activate the
            // shortcut editor instead. Themes still wrap to the last item.
            if SHOTS.with_borrow(|s| s.len() == 4) {
                key(VK_UP);
            }
            key(VK_RETURN);
        }
        _ => {
            EndMenu();
        }
    }
}

pub(super) unsafe fn verify(ui: &Ui, theme: Theme) {
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    for left in [false, true] {
        let dpi = 96;
        let menu = fixture(ui, theme, dpi);
        let root = menu.root();
        let settings = submenu(&menu, root, "Настройки");
        let (ids, expected) = if left {
            let card = submenu(&menu, settings, "Карточка");
            (
                vec![root, settings, card, submenu(&menu, card, "Тема")],
                CARD_THEME + Theme::ALL.len() as u32 - 1,
            )
        } else {
            (
                vec![
                    root,
                    settings,
                    submenu(&menu, settings, "Переключение выходов"),
                ],
                EDIT_CYCLE,
            )
        };
        MENUS.replace(ids.clone());
        SHOTS.take();
        FIRST_OPEN.take();
        for (step_id, ms) in [
            (901, 140),
            (902, 300),
            (903, 490),
            (906, if left { 510 } else { 685 }),
            (904, 980),
            (905, 2600),
        ] {
            assert_ne!(SetTimer(ui.host, step_id, ms, Some(step)), 0)
        }
        let anchor = POINT {
            x: if left { sw - 16 } else { 390 },
            y: (sh - 80).min(650),
        };
        let command = menu.track(ui.host, anchor);
        for id in 901..=906 {
            KillTimer(ui.host, id);
        }
        let shots = SHOTS.take();
        let direction = if left { "left" } else { "right" };
        println!(
            "{} {direction} layers={} cmd={command}",
            theme.token(),
            shots.len()
        );
        for (i, s) in shots.iter().enumerate() {
            let r = s.bounds;
            println!(
                "{i}: {} {} - {} {} hit={} corners={} nc={} region={}",
                r.left, r.top, r.right, r.bottom, s.hit, s.corner, s.nc, s.region
            );
            export(
                &format!("{}-{direction}-{i}", theme.token()),
                r.right - r.left,
                r.bottom - r.top,
                &s.pixels,
            );
        }
        assert_eq!(shots.len(), ids.len());
        assert_eq!(command, expected);
        let initial = FIRST_OPEN.take().expect("first opening");
        let last = shots.last().unwrap();
        assert_eq!(initial.id, last.id);
        assert_eq!(initial.bounds.left, last.bounds.left);
        assert_eq!(initial.bounds.right, last.bounds.right);
        for popup in shots.iter().chain([&initial]) {
            let colors = popup
                .pixels
                .iter()
                .map(|x| x & 0xffffff)
                .collect::<std::collections::BTreeSet<_>>();
            assert!(
                colors.len() > 12,
                "menu has no visible content ({} colors)",
                colors.len()
            );
        }
        for (i, s) in shots.iter().enumerate() {
            assert_eq!(ids[i], s.id);
            assert_eq!(s.hit, 0);
            assert!(s.region || (s.corner == DWMWCP_ROUND as u32 && s.nc == 1));
            assert!(s.bounds.left >= 0 && s.bounds.right <= sw);
        }
        if sw >= 1220 {
            for w in shots.windows(2) {
                let (a, b) = (w[0].bounds, w[1].bounds);
                assert_eq!(
                    if left {
                        a.left - b.right
                    } else {
                        b.left - a.right
                    },
                    px(dpi, 4)
                );
            }
        }
        assert_eq!(GetWindowLongPtrW(ui.host, GWLP_USERDATA), 0);
        for index in if left { [2, 3, 4] } else { [1, 0, 4] } {
            verify_shortcut(ui, &menu, anchor, left, theme, index);
        }
    }
}

// Drive exactly the notification USER32 sends on a right release. No
// SetCursorPos, synthetic input or input-desktop window is involved.
unsafe extern "system" fn right_release(host: HWND, _: u32, id: usize, _: u32) {
    KillTimer(host, id);
    let key = |v: u16| {
        PostMessageW(host, WM_KEYDOWN, v as usize, 0);
    };
    match id {
        915 => {
            for _ in 0..5 {
                key(VK_DOWN)
            }
            key(VK_RIGHT);
        }
        910..=914 => {
            let (root, source) = MENUS.with_borrow(|ids| (ids[0], ids[ids.len() - 2]));
            // The "Другие выходы" branch itself is not an output.
            SendMessageW(host, WM_MENURBUTTONUP, 4, root as isize);
            SendMessageW(
                host,
                WM_MENURBUTTONUP,
                if id == 914 { 0 } else { id - 910 },
                source as isize,
            );
        }
        916 => {
            let ids = MENUS.take();
            SHOTS.replace(ids.into_iter().filter_map(|m| capture(m)).collect());
            key(VK_UP);
            key(VK_RETURN);
        }
        _ => {
            EndMenu();
        }
    }
}

unsafe fn verify_shortcut(
    ui: &Ui,
    menu: &Prepared,
    p: POINT,
    left: bool,
    theme: Theme,
    index: usize,
) {
    let root = menu.root();
    let mut ids = vec![root];
    if index == 4 {
        ids.push(submenu(menu, root, "Другие выходы"));
        assert_ne!(SetTimer(ui.host, 915, 120, Some(right_release)), 0);
    }
    let opts = menu
        .native
        .options_for(*ids.last().unwrap(), if index == 4 { 0 } else { index })
        .unwrap();
    ids.push(opts);
    let layers = ids.len();
    MENUS.replace(ids);
    SHOTS.take();
    let delay = if index == 4 { 165 } else { 0 };
    for (id, ms) in [
        (910 + index, 145 + delay),
        (916, 440 + delay),
        (917, 1450),
        (918, 2100),
    ] {
        assert_ne!(SetTimer(ui.host, id, ms, Some(right_release)), 0);
    }
    let cmd = menu.track(ui.host, p);
    for id in 910..=918 {
        KillTimer(ui.host, id);
    }
    let shots = SHOTS.take();
    println!(
        "{} right-click idx={index} layers={} cmd={cmd}",
        theme.token(),
        shots.len()
    );
    assert_eq!(shots.len(), layers);
    let last = if matches!(index, 1 | 2) { COLOR + 3 } else { 3 };
    assert_eq!(cmd, FIRST + ACTIONS * index as u32 + last);
    let a = shots[layers - 2].bounds;
    let b = shots[layers - 1].bounds;
    assert_eq!(
        if left {
            a.left - b.right
        } else {
            b.left - a.right
        },
        4
    );
    assert!(!menu.in_context.get());
    assert_eq!(GetWindowLongPtrW(ui.host, GWLP_USERDATA), 0);
}

// Reuse the native menu harness on a private, never activated desktop.
// The control is initially disabled, becomes checked during TrackPopupMenuEx,
// then is selected with a message sent only to our own test HWND.
#[cfg(feature = "airpods-controls")]
pub(super) unsafe fn verify_listening(ui: &Ui, theme: Theme) {
    use crate::noise::{control::Reading, Mode};
    let initial = Reading::Known(Mode::Transparent);
    ui.mode_fixture.set(Some(initial));
    let (menu, device, opts) = super::listening_cases::configured(ui, theme, 96, true);
    ui.mode_fixture.set(None);
    ui.mode_dpi.set(None);
    let root = menu.root();
    let base = FIRST + 3 * ACTIONS + NOISE;
    assert_ne!(GetMenuState(opts, base, MF_BYCOMMAND) & MFS_DISABLED, 0);
    MENUS.replace(vec![root, opts]);
    SHOTS.take();
    for (id, ms) in [(913, 140), (916, 560), (917, 1550), (918, 2200)] {
        assert_ne!(SetTimer(ui.host, id, ms, Some(right_release)), 0);
    }
    let cmd = menu.track(ui.host, POINT { x: 460, y: 540 });
    for id in 910..=918 {
        KillTimer(ui.host, id);
    }
    let shots = SHOTS.take();
    assert_eq!(shots.len(), 2);
    assert_eq!(cmd, base + 2);
    assert_ne!(GetMenuState(opts, base + 1, MF_BYCOMMAND) & MF_CHECKED, 0);
    assert_eq!(
        GetMenuState(opts, base + 2, MF_BYCOMMAND) & (MFS_DISABLED | MF_CHECKED),
        0
    );
    assert_ne!(GetMenuState(root, FIRST, MF_BYCOMMAND) & MF_CHECKED, 0);
    assert_eq!(GetWindowLongPtrW(ui.host, GWLP_USERDATA), 0);
    let Some(job) = menu.listening.claim(cmd) else {
        panic!("menu did not retain the transaction");
    };
    assert_eq!(job.current(), Some(initial));
    assert!(job.start(&device, Mode::Cancel));
    let start = os::clock();
    while !job.done() {
        assert!(os::clock().saturating_sub(start) < 2_000);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(job.finish(), Some(Mode::Cancel));
    let b = shots[1].bounds;
    let a = shots[0].bounds;
    let gap = (b.left - a.right).max(a.left - b.right);
    assert_eq!(gap, 4);
    export(
        &format!("listening-native-{}", theme.token()),
        b.right - b.left,
        b.bottom - b.top,
        &shots[1].pixels,
    );
    println!(
        "{} native AirPods menu, confirmed change, {gap}px gap",
        theme.token()
    );
}
