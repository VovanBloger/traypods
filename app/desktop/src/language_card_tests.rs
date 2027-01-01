//! Paint the same pixels as a device popup without ever presenting a window.
use super::*;
use crate::{i18n::Language, models::Appearance};

#[test]
fn language_cards_show_correct_content_without_changing_geometry() {
    let mut sizes = Vec::new();
    for (lc, lang) in [("ru", Language::RU), ("en", Language::EN)] {
        lang.apply();
        let start = sizes.len();
        for (name, panel, title, line) in [
            (
                "nearby",
                Panel::Device(Kind::Max),
                "AirPods Max",
                tr!(Nearby),
            ),
            ("shortcut", Panel::Key, tr!(NextOutput), tr!(PressShortcut)),
            (
                "mini-status",
                Panel::Status,
                tr!(StationMini),
                tr!(SpeakerConnected),
            ),
            ("muted", Panel::Volume(Kind::Max), "AirPods Max", tr!(Muted)),
        ] {
            let view = Card {
                appearance: if name == "mini-status" {
                    Default::default()
                } else {
                    Appearance::SpaceGray
                },
                panel,
                title: title.into(),
                line: line.into(),
                level: (name == "muted").then_some((70, true)),
                power: (name == "nearby").then_some(Charge::Estimate(90, None)),
                ok: true,
                connect: name == "nearby",
            };
            for (theme, colors) in [
                ("light", &crate::theme::LIGHT),
                ("dark", &crate::theme::DARK),
            ] {
                for dpi in [96, 144] {
                    let mut c = Canvas::draw(&view, dpi, 5410, colors).unwrap();
                    let (width, height) = (c.width, c.height);
                    sizes.push((width, height));
                    assert_eq!(c.pixels().len(), (width * height) as usize);
                    assert!(c.pixels().iter().any(|v| *v != 0));
                    if let Some(dir) = std::env::var_os("TRAYPODS_PREVIEW") {
                        let mut bgra = Vec::new();
                        bgra.extend(width.to_le_bytes());
                        bgra.extend(height.to_le_bytes());
                        for pix in c.pixels() {
                            bgra.extend(pix.to_le_bytes());
                        }
                        std::fs::write(
                            std::path::PathBuf::from(dir)
                                .join(format!("lang-{lc}-{theme}-{dpi}-{name}.bgra")),
                            bgra,
                        )
                        .unwrap();
                    }
                }
            }
        }
        if start > 0 {
            assert_eq!(&sizes[..start], &sizes[start..]);
        }
    }
}
