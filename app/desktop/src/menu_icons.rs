use super::*;
#[test]
#[ignore = "export native premultiplied menu DIBs for comparison"]
fn menu_contact_sheet() {
    if let Ok(dir) = std::env::var("TRAYPODS_FRAME_CACHE") {
        crate::library::with_cache(dir, export);
    } else {
        export()
    }
}
fn export() {
    use crate::models::{Appearance::*, BeatsStyle::*, FifineColor, StationColor::*};
    use std::{env, fs, path::PathBuf};
    let dir = PathBuf::from(env::var_os("TRAYPODS_PREVIEW").unwrap());
    fs::create_dir_all(&dir).unwrap();
    let rows = [
        ("max", Kind::Max, SpaceGray),
        ("vault", Kind::Phones, Vault),
        ("mini", Kind::Mini, Station(White)),
        ("tower", Kind::Tower, Station(Navy)),
        ("fifine", Kind::Speaker, Fifine(FifineColor::Black)),
        ("pro", Kind::Buds, Neutral),
        ("beats", Kind::Buds, Beats(Hook)),
        ("max-light", Kind::Max, Silver),
        ("tower-light", Kind::Tower, Station(White)),
        ("fifine-light", Kind::Speaker, Fifine(FifineColor::White)),
        ("heads", Kind::Phones, Neutral),
        ("monitor", Kind::Speaker, Neutral),
        ("classic", Kind::Buds, LongStem),
        ("open", Kind::Buds, OpenFit),
        ("wire", Kind::Buds, Beats(Wire)),
        ("sport", Kind::Buds, Beats(Sport)),
        ("in-ear", Kind::Buds, Beats(InEar)),
        ("wing", Kind::Buds, Beats(Wing)),
        ("mini-blue", Kind::Mini, Station(Navy)),
    ];
    for dark in [false, true] {
        let dir = if dark { dir.clone() } else { dir.join("light") };
        fs::create_dir_all(&dir).unwrap();
        for (label, kind, a) in rows {
            for dpi in [96, 120, 144, 192, 288] {
                let g = Canvas::glyph(kind, dpi, a, dark).unwrap();
                fs::write(dir.join(format!("{label}-{dpi}.bgra")), pixels(&g)).unwrap();
            }
        }
    }
}

fn pixels(g: &Glyph) -> Vec<u8> {
    let mut b = BITMAP::default();
    unsafe {
        GdiFlush();
        assert_ne!(
            GetObjectW(
                g.0,
                core::mem::size_of::<BITMAP>() as i32,
                (&mut b as *mut BITMAP).cast()
            ),
            0
        );
        assert_eq!(b.bmBitsPixel, 32);
        assert_eq!(b.bmWidth, b.bmHeight);
        assert!(!b.bmBits.is_null());
        core::slice::from_raw_parts(
            b.bmBits.cast::<u8>(),
            (b.bmWidthBytes * b.bmHeight) as usize,
        )
        .to_vec()
    }
}

#[test]
fn every_finish_uses_the_same_uncropped_silhouette_on_both_backgrounds() {
    for (kind, look) in crate::mesh::fidelity::CASES {
        for dpi in [96, 120, 144, 168, 192, 240, 288, 384] {
            let n = px(22, dpi) as usize;
            let light = pixels(&Canvas::glyph(kind, dpi, look, false).unwrap());
            let dark = pixels(&Canvas::glyph(kind, dpi, look, true).unwrap());
            assert_ne!(dark, light);
            assert_eq!(dark.len(), n * n * 4);
            let mut visible = 0;
            for (i, (a, b)) in dark
                .as_chunks::<4>()
                .0
                .iter()
                .zip(light.as_chunks::<4>().0)
                .enumerate()
            {
                assert_eq!(a[3], b[3]);
                assert!(a[..3].iter().chain(&b[..3]).all(|&v| v <= a[3]));
                if a[3] >= 128 {
                    visible += 1;
                    assert!(
                        i % n != 0 && i % n != n - 1 && i / n != 0 && i / n != n - 1,
                        "visible pixel on edge {kind:?} {look:?} {dpi} at {i}"
                    );
                }
            }
            assert!(
                visible > n * n / 30,
                "{kind:?} {look:?} tiny glyph at {dpi}"
            );
        }
    }
}

#[test]
fn community_glyph_needs_no_asset_and_respects_the_selected_finish() {
    use crate::{
        library::{tests::Lab, with_cache},
        model_file::{Look, Model},
    };
    let model = Box::leak(Box::new(
        Model::parse(include_str!("../../examples/studio-4.traypods")).unwrap(),
    ));
    let lab = Lab::new();
    let draw = |index| {
        let appearance = Appearance::Custom(Look { model, index });
        assert!(crate::mesh::Family::find(Kind::Speaker, appearance).is_none());
        pixels(&Canvas::glyph(Kind::Speaker, 96, appearance, true).unwrap())
    };
    with_cache(lab.cache.clone(), || {
        let a = draw(0);
        assert_ne!(a, draw(1));
        assert_ne!(a, draw(2));
        assert_eq!(a, draw(0));
        assert!(!std::path::Path::new(&lab.cache).exists());
    });
}
