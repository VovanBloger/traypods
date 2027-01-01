//! Native menu, synthetic endpoints. No real tray registration or audio calls.
use super::*;
use crate::i18n::Language;

#[test]
fn bilingual_menu_command_ids_icons_checks_and_layout() {
    let mut ui = Ui::new().unwrap();
    ui.offscreen = true;
    ui.registered.push(BIND); // simulate existing shortcut; do not register it
    let mut seen = 0;
    for (code, language) in [
        ("ru", Language::RU),
        ("en", Language::EN),
        ("auto", Language::WINDOWS),
    ] {
        language.apply();
        for theme in [Theme::Light, Theme::Dark] {
            for (dpi, auto) in [96, 120, 144, 192]
                .into_iter()
                .flat_map(|dpi| [(dpi, true), (dpi, false)])
            {
                #[cfg(feature = "airpods-controls")]
                ui.mode_dpi.set(Some(dpi));
                let (mut settings, mut devices) = endpoints(theme);
                // Demonstrate that nickname, ampersand and localized model labels are independent.
                devices[4].name = "Монитор A & B".into();
                settings.language = language;
                settings.island = true;
                settings.auto_updates = auto;
                let native = ui
                    .build_menu(
                        &devices,
                        &settings,
                        &devices[0].id,
                        |d| {
                            (
                                (d.kind == Kind::Max).then_some(Charge::Estimate(90, None)),
                                settings.product_appearance(d),
                            )
                        },
                        true,
                        None,
                    )
                    .unwrap();
                let menu = Prepared::new(
                    native,
                    theme.resolve(theme::windows_light),
                    dpi,
                    px(dpi, 1280),
                )
                .unwrap();
                let root = menu.root();
                let prefs = submenu(&menu, root, tr!(Settings));
                let others = submenu(&menu, root, tr!(OtherOutputs));
                let choose = submenu(&menu, prefs, tr!(Language));
                let card = submenu(&menu, prefs, tr!(Card));
                let updates_title = if auto {
                    tr!(UpdatesAuto)
                } else {
                    tr!(UpdatesManual)
                };
                let updates = submenu(&menu, prefs, updates_title);
                let volume = submenu(&menu, prefs, tr!(Volume));
                let cycle = submenu(&menu, prefs, tr!(CycleSettings));
                let mini = menu.native.options_for(root, 1).unwrap();
                let style = menu.style.as_ref().unwrap();
                assert!(style
                    .rows
                    .iter()
                    .any(|r| r.menu == others && title(r) == "Монитор A & B"));
                assert!(style
                    .rows
                    .iter()
                    .any(|r| r.menu == root && title(r) == tr!(Settings) && r.symbol == 0xe713));
                assert!(style.rows.iter().any(|r| r.menu == root
                    && title(r) == tr!(OtherOutputs)
                    && r.symbol == 0xe712));
                let system = language != Language::EN;
                let labels = style
                    .rows
                    .iter()
                    .filter(|r| r.menu == choose)
                    .map(title)
                    .collect::<Vec<_>>();
                assert_eq!(labels.len(), Language::ALL.len());
                assert_eq!(
                    &labels[..3],
                    [
                        if system {
                            "Как в Windows"
                        } else {
                            "Follow Windows"
                        },
                        "Русский",
                        "English"
                    ]
                );
                let root_titles = style
                    .rows
                    .iter()
                    .filter(|r| r.menu == root)
                    .map(title)
                    .collect::<Vec<_>>();
                assert!(root_titles.contains(
                    &if system {
                        "Закрыть приложение"
                    } else {
                        "Quit TrayPods"
                    }
                    .to_owned()
                ));
                assert!(root_titles.contains(
                    &if system {
                        "Станция Мини 2"
                    } else {
                        "Station Mini 2"
                    }
                    .to_owned()
                ));
                assert!(root_titles.contains(&"Vault White".to_owned()));
                let tooltip = ui.data();
                assert_eq!(
                    os::text(&tooltip.szTip),
                    if system {
                        "TrayPods · Аудиовыходы"
                    } else {
                        "TrayPods · Audio outputs"
                    }
                );
                menu.with_owner(ui.host, || unsafe {
                    assert_ne!(GetMenuState(root, FIRST, MF_BYCOMMAND) & MF_CHECKED, 0);
                    let state = GetMenuState(updates, UPDATE_AUTO, MF_BYCOMMAND);
                    assert_ne!(state, u32::MAX);
                    assert_eq!(state & MF_CHECKED != 0, auto);
                    assert_eq!(
                        GetMenuState(updates, UPDATE_CHECK, MF_BYCOMMAND)
                            & (MF_DISABLED | MF_GRAYED),
                        0
                    );
                    assert_ne!(tr!(UpdatesAuto), tr!(UpdatesManual));
                    assert!(style
                        .rows
                        .iter()
                        .any(|r| r.menu == updates && title(r) == tr!(AutoCheck)));
                    for (i, option) in Language::ALL.into_iter().enumerate() {
                        let state = GetMenuState(choose, LANGUAGE + i as u32, MF_BYCOMMAND);
                        assert_ne!(state, u32::MAX);
                        assert_eq!(state & MF_CHECKED != 0, option == language);
                    }
                    // Validate the width actually available to the text incl. hotkey and check mark.
                    for r in &style.rows {
                        let needed = style.extent(style.font, &r.text[..r.title_len]).unwrap()
                            + if r.key_width > 0 {
                                r.key_width + px(dpi, 16)
                            } else {
                                0
                            };
                        assert!(
                            needed <= r.width - r.inset - px(dpi, 37),
                            "truncation {code} {dpi} {}: {needed} / {}",
                            title(r),
                            r.width - r.inset - px(dpi, 37)
                        );
                    }
                    if dpi == 96 || dpi == 144 {
                        for (level, hot, id) in [
                            (root, tr!(Settings), "root"),
                            (prefs, tr!(Language), "settings"),
                            (choose, language.label(), "language"),
                            (card, "", "card"),
                            (volume, "", "volume"),
                            (cycle, "", "switch"),
                            (mini, "", "mini"),
                            (updates, "", "updates"),
                        ] {
                            if !auto && !matches!(id, "settings" | "updates") {
                                continue;
                            }
                            let suffix = if auto { "" } else { "-manual" };
                            let prefix =
                                format!("lang-{code}-{}-{dpi}-{id}{suffix}", theme.token());
                            render(
                                &ui,
                                &menu,
                                level,
                                hot,
                                (code != "auto" || id == "language").then_some(prefix.as_str()),
                            );
                        }
                    }
                });
                seen += 1;
            }
        }
    }
    ui.registered.clear();
    assert_eq!(seen, 48);
}
