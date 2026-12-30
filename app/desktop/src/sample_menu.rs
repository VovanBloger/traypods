//! Only in the offline demo. No endpoints, setters, INIs or hotkeys.
use super::*;

impl Ui {
    pub(crate) fn choose_sample(&self) -> Option<(Kind, Appearance, Theme)> {
        use Appearance::{Fifine, Neutral, SpaceGray, Station, Vault};
        let examples = [
            (Kind::Max, SpaceGray, "AirPods Max"),
            (Kind::Phones, Vault, "Vault White"),
            (Kind::Mini, Station(StationColor::White), "Станция Мини 2"),
            (Kind::Tower, Station(StationColor::Navy), "Станция Макс"),
            (
                Kind::Tower,
                Station(StationColor::White),
                "Станция Макс  ·  белая",
            ),
            (
                Kind::Speaker,
                Fifine(FifineColor::Black),
                "FIFINE  ·  чёрный",
            ),
            (
                Kind::Speaker,
                Fifine(FifineColor::White),
                "FIFINE  ·  белый",
            ),
            (Kind::Buds, Neutral, "AirPods Pro"),
        ];
        let (area, dpi) = monitor(false);
        let mut p = POINT::default();
        unsafe {
            GetCursorPos(&mut p);
        }
        let mut dark = !theme::windows_light();
        loop {
            let theme = if dark { Theme::Dark } else { Theme::Light };
            let colors = theme.resolve(theme::windows_light);
            let mut tree = MenuTree {
                root: Menu::new(),
                colors,
                cycle: null_mut(),
                devices: Vec::new(),
                _images: Vec::new(),
            };
            if tree.root.0.is_null() {
                return None;
            }
            tree.root
                .add(1, "Демо  ·  звук не переключается", false, false);
            tree.root.line();
            for (i, &(kind, a, label)) in examples.iter().enumerate() {
                let id = FIRST + i as u32 * ACTIONS;
                tree.root.add(id, label, false, true);
                if let Some(g) = Canvas::glyph(kind, dpi, a, dark) {
                    tree.root.bitmap(id, g.0);
                    tree._images.push(((kind, a), Rc::new(g)));
                }
            }
            tree.root.line();
            tree.root.add(
                CARD_THEME,
                if dark {
                    "Светлая тема"
                } else {
                    "Тёмная тема"
                },
                false,
                true,
            );
            tree.root.add(EXIT, "Закрыть демо", false, true);
            let popup = if tray_menu::high_contrast() {
                tray_menu::Prepared::plain(tree)
            } else {
                tray_menu::Prepared::new(tree, colors, dpi, area.right - area.left)?
            };
            unsafe {
                SetForegroundWindow(self.host);
            }
            let cmd = popup.track(self.host, p);
            if cmd == CARD_THEME {
                dark = !dark;
                continue;
            }
            let index = cmd.checked_sub(FIRST)?;
            if index % ACTIONS != 0 {
                return None;
            }
            let &(kind, a, _) = examples.get((index / ACTIONS) as usize)?;
            return Some((kind, a, theme));
        }
    }
}
