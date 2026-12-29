use super::*;
use crate::theme::{DARK, LIGHT};

fn sample(kind: Kind) -> Card {
    let mut c = Card::status("Vault White", "Подключены");
    c.panel = Panel::Device(kind);
    c.level = Some((58, false));
    c.appearance = Appearance::Vault;
    c.ok = true;
    c
}
#[test]
fn capsule_stays_interactive_only_while_the_track_is_visible() {
    let mut old = 0.;
    for ms in 0..=450 {
        let k = island::opening(ms, 800);
        assert!((old..=1.).contains(&k));
        old = k;
        if let Some((a, b, y)) = island::track(k) {
            assert!(a < b && a >= 90 && b <= 256);
            assert_eq!(Card::on_track((a, b, y), a, y, false), Some(0));
            assert_eq!(Card::on_track((a, b, y), b, y, false), Some(100));
        }
    }
    assert!(island::track(0.).is_none());
    assert_eq!(island::track(old), Some((91, 255, 62)));
    assert_eq!(island::opacity(100, 900), 255);
    assert_eq!(island::opacity(900, 0), 0);
    assert_eq!(island::opening(1600, 50), 0.);
}
#[test]
fn island_is_premultiplied_and_fits_at_extreme_values() {
    let mut c = sample(Kind::Phones);
    c.panel = Panel::Island(Kind::Phones);
    c.title = "Длинное название устройства, в том числе & служебные символы и 🎵".into();
    for dpi in [96, 120, 144, 192] {
        for ms in [0, 90, 150, 240, 430, 1710] {
            for level in [(0, true), (1, false), (100, false)] {
                c.level = Some(level);
                let mut d = Canvas::draw(&c, dpi, ms, &DARK).unwrap();
                let (w, h) = (d.width as usize, d.height as usize);
                let buffer = d.pixels();
                for (i, &bgra) in buffer.iter().enumerate() {
                    let alpha = bgra >> 24;
                    assert!(
                        (bgra & 255) <= alpha
                            && ((bgra >> 8) & 255) <= alpha
                            && ((bgra >> 16) & 255) <= alpha
                    );
                    if i % w == 0 || i % w == w - 1 || i < w || i >= w * (h - 1) {
                        assert_eq!(alpha, 0, "clipped {dpi} {ms} {i}");
                    }
                }
            }
        }
    }
}
#[test]
fn hover_cache_is_reversible_and_keeps_charge_and_title_in_sync() {
    let mut c = sample(Kind::Phones);
    let mut cache = Backdrop::default();
    let draw = |c: &Card, cache: &mut Backdrop| {
        let mut d = Canvas::draw_frame(c, 80, 2640, &LIGHT, None, cache).unwrap();
        d.pixels().to_vec()
    };
    let base = draw(&c, &mut cache);
    cache.slider = true;
    assert!(draw(&c, &mut cache) != base);
    cache.slider = false;
    assert!(draw(&c, &mut cache) == base);
    c.power = Some(Charge::System(58));
    c.title = "Обновлённое имя".into();
    let changed = draw(&c, &mut cache);
    assert!(changed != base && changed == draw(&c, &mut Backdrop::default()));
    c.level = Some((0, true));
    assert!(draw(&c, &mut cache) == changed);
}
