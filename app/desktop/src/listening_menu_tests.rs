//! The menu host and GDI painter are real. All endpoints and reports are synthetic.
use super::*;
use crate::noise::{
    control::{Reading, CHOICES},
    Mode,
};
use std::{
    thread,
    time::{Duration, Instant},
};

const ID: u32 = FIRST + 3 * ACTIONS;
const BASE: u32 = ID + NOISE;

pub(super) fn configured(
    ui: &Ui,
    theme: Theme,
    dpi: u32,
    active: bool,
) -> (Prepared, Device, HMENU) {
    let (s, mut ds) = endpoints(theme);
    ds[3].active = active;
    ui.mode_dpi.set(Some(dpi));
    let raw = ui
        .build_menu(
            &ds,
            &s,
            &ds[0].id,
            |d| (None, s.product_appearance(d)),
            true,
            None,
        )
        .unwrap();
    let opts = raw
        .devices
        .iter()
        .find(|r| r.command == ID)
        .unwrap()
        .options
        .0;
    let menu = Prepared::new(raw, theme.resolve(theme::windows_light), dpi, px(dpi, 1280)).unwrap();
    (menu, ds[3].clone(), opts)
}

unsafe fn state(opts: HMENU, value: Option<Reading>) {
    for (i, (m, _)) in CHOICES.iter().enumerate() {
        let bits = GetMenuState(opts, BASE + i as u32, MF_BYCOMMAND);
        assert_ne!(bits, u32::MAX);
        assert_eq!(bits & (MF_GRAYED | MF_DISABLED) == 0, value.is_some());
        assert_eq!(bits & MF_CHECKED != 0, value == Some(Reading::Known(*m)));
    }
}

#[test]
fn absent_provider_offline_apple_and_non_apple_never_show_controls() {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    for (active, provider) in [(true, false), (false, true), (true, true)] {
        ui.mode_fixture.set(provider.then_some(Reading::Adaptive));
        let (menu, _, _) = configured(&ui, Theme::Dark, 96, active);
        for row in &menu.native.devices {
            let expected = provider && active && row.command == ID;
            assert_eq!(row.listening.is_some(), expected);
            #[cfg(feature = "airpods-bridge")]
            unsafe {
                assert_eq!(
                    GetMenuState(row.options.0, AIRPODS_SETUP, MF_BYCOMMAND) != u32::MAX,
                    active && !provider && row.command == ID
                );
            }
            for n in 0..3 {
                unsafe {
                    assert_eq!(
                        GetMenuState(row.options.0, row.command + NOISE + n, MF_BYCOMMAND)
                            != u32::MAX,
                        expected
                    );
                    assert_eq!(
                        GetMenuState(menu.native.cycle, row.command + NOISE + n, MF_BYCOMMAND),
                        u32::MAX
                    );
                }
            }
        }
    }
}

#[test]
fn menu_checks_the_confirmed_mode_and_emits_only_its_own_selection() {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    for (i, reading) in [
        Reading::Known(Mode::Off),
        Reading::Known(Mode::Transparent),
        Reading::Known(Mode::Cancel),
        Reading::Adaptive,
    ]
    .into_iter()
    .enumerate()
    {
        ui.mode_fixture.set(Some(reading));
        let (menu, dev, opts) = configured(&ui, Theme::Light, 120, true);
        menu.with_owner(ui.host, || unsafe {
            let probe = &menu.listening;
            state(opts, None);
            let cmd = BASE + ((i + 1) % 3) as u32;
            probe.begin(ui.host, &menu.native, opts);
            let limit = Instant::now() + Duration::from_secs(3);
            loop {
                probe.update(ui.host);
                if GetMenuState(opts, BASE, MF_BYCOMMAND) & (MF_GRAYED | MF_DISABLED) == 0 {
                    break;
                }
                assert!(Instant::now() < limit);
                thread::sleep(Duration::from_millis(1));
            }
            state(opts, Some(reading));
            probe.end(ui.host, cmd);
            let job = probe.claim(cmd).unwrap();
            assert!(probe.claim(cmd).is_none());
            let wanted = CHOICES[(cmd - BASE) as usize].0;
            assert!(job.start(&dev, wanted));
            while !job.done() {
                assert!(Instant::now() < limit);
                thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(job.finish(), Some(wanted));
            assert_ne!(
                GetMenuState(menu.root(), FIRST, MF_BYCOMMAND) & MF_CHECKED,
                0
            );
            assert_eq!(GetMenuState(menu.root(), ID, MF_BYCOMMAND) & MF_CHECKED, 0);
        });
    }
}

#[test]
fn early_cancel_wrong_key_and_wrong_menu_cannot_steal_a_reading() {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    ui.mode_fixture.set(Some(Reading::Known(Mode::Off)));
    let (menu, _, opts) = configured(&ui, Theme::Dark, 144, true);
    menu.with_owner(ui.host, || unsafe {
        let host = ui.host;
        let p = &menu.listening;
        p.begin(host, &menu.native, opts);
        p.end(host, BASE);
        assert!(p.claim(BASE).is_none());
        for (pick, claim) in [
            (0, 0),
            (ID + 1, ID + 1),
            (BASE + 2, BASE + 1),
            (BASE + 3, BASE + 3),
            (FIRST + NOISE, FIRST + NOISE),
        ] {
            p.begin(host, &menu.native, opts);
            let until = Instant::now() + Duration::from_secs(3);
            while GetMenuState(opts, BASE, MF_BYCOMMAND) & (MF_GRAYED | MF_DISABLED) != 0 {
                p.update(host);
                assert!(Instant::now() < until);
                thread::sleep(Duration::from_millis(1));
            }
            p.end(host, pick);
            assert!(p.claim(claim).is_none());
            assert!(p.claim(pick).is_none());
            p.update(host);
        }
    });
}

#[test]
fn listening_menu_gallery() {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    for (theme, label, selected, hot) in [
        (Theme::Dark, "dark", Mode::Cancel, "Прозрачность"),
        (Theme::Light, "light", Mode::Transparent, "Шумоподавление"),
    ] {
        let reading = Reading::Known(selected);
        ui.mode_fixture.set(Some(reading));
        for dpi in [96, 144, 192] {
            let (menu, _, opts) = configured(&ui, theme, dpi, true);
            let titles = menu
                .style
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .filter(|r| r.menu == opts)
                .map(title)
                .collect::<Vec<_>>();
            for (_, caption) in CHOICES {
                assert!(titles.iter().any(|t| t == crate::i18n::text(caption)));
            }
            menu.with_owner(ui.host, || unsafe {
                state(opts, None);
                super::super::listening::show(opts, BASE, Some(reading));
                state(opts, Some(reading));
                render(
                    &ui,
                    &menu,
                    opts,
                    hot,
                    Some(&format!("listening-{label}-{dpi}")),
                );
                super::super::listening::show(opts, BASE, None);
                state(opts, None);
            });
        }
    }
}

#[cfg(feature = "airpods-bridge-lab")]
#[test]
#[ignore = "requires the separate audited bench executable"]
fn real_menu_through_supervisor_and_synthetic_radio() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::windows::process::CommandExt,
        process::{Child, Command, Stdio},
    };
    struct Server(Child);
    impl Drop for Server {
        fn drop(&mut self) {
            if self.0.try_wait().ok().flatten().is_none() {
                let _ = self.0.kill();
            }
            let _ = self.0.wait();
        }
    }
    let program = std::path::PathBuf::from(std::env::var_os("TRAYPODS_MENU_BENCH").unwrap());
    assert!(program.is_absolute());
    let mut server = Server(
        Command::new(program)
            .arg("--menu-lab")
            .creation_flags(0x0800_0000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut lines = BufReader::new(server.0.stdout.take().unwrap()).lines();
    let first = lines.next().unwrap().unwrap();
    let name = first
        .strip_prefix("READY ")
        .unwrap_or_else(|| panic!("{first}"));
    let pid = server.0.id();
    let mut signal = |byte: u8, expected: &str| {
        server.0.stdin.as_mut().unwrap().write_all(&[byte]).unwrap();
        assert_eq!(lines.next().unwrap().unwrap(), expected);
    };
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    ui.mode_fixture.set(Some(Reading::Adaptive));
    let (menu, dev, opts) = configured(&ui, Theme::Dark, 120, true);
    let host = ui.host;
    let probe = &menu.listening;
    let choose = |from: Mode, want: Mode, confirm: bool| {
        menu.with_owner(host, || unsafe {
            probe.bench.replace(Some((name.to_owned(), pid)));
            probe.begin(host, &menu.native, opts);
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                probe.update(host);
                if GetMenuState(opts, BASE, MF_BYCOMMAND) & (MF_GRAYED | MF_DISABLED) == 0 {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "no status for {from:?}, requesting {want:?}"
                );
                thread::sleep(Duration::from_millis(5));
            }
            state(opts, Some(Reading::Known(from)));
            let cmd = BASE + CHOICES.iter().position(|&(m, _)| m == want).unwrap() as u32;
            probe.end(host, cmd);
            let job = probe.claim(cmd).unwrap();
            assert!(job.start(&dev, want));
            while !job.done() {
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(job.finish(), confirm.then_some(want));
            assert_ne!(
                GetMenuState(menu.root(), FIRST, MF_BYCOMMAND) & MF_CHECKED,
                0
            );
            println!("menu {from:?} -> {want:?} confirmed={confirm}");
        })
    };
    choose(Mode::Transparent, Mode::Cancel, true);
    choose(Mode::Cancel, Mode::Cancel, true);
    signal(b'+', "OK");
    choose(Mode::Cancel, Mode::Off, false);
    signal(b'-', "OK");
    choose(Mode::Cancel, Mode::Off, true);
    choose(Mode::Off, Mode::Transparent, true);
    signal(b'Q', "RETURNED");
    assert!(server.0.wait().unwrap().success());
}
