//! Capture 33 products/finishes at two backgrounds, multiple resolutions,
//! glyph sizes and a full 60 Hz sweep. The reference is captured from
//! tag v0.1.13 (x86_64-pc-windows-gnu, release) with this same test.
use super::*;
use crate::models::{Appearance::*, BeatsStyle::*, FifineColor, StationColor::*};
pub(crate) const CASES: [(Kind, Appearance); 33] = [
    (Kind::Max, Neutral),
    (Kind::Max, SpaceGray),
    (Kind::Max, Silver),
    (Kind::Max, SkyBlue),
    (Kind::Max, Pink),
    (Kind::Max, Green),
    (Kind::Max, Midnight),
    (Kind::Max, Blue),
    (Kind::Max, Purple),
    (Kind::Buds, Neutral),
    (Kind::Buds, LongStem),
    (Kind::Buds, OpenFit),
    (Kind::Phones, Beats(Headband)),
    (Kind::Buds, Beats(Wire)),
    (Kind::Buds, Beats(Hook)),
    (Kind::Buds, Beats(Sport)),
    (Kind::Buds, Beats(InEar)),
    (Kind::Buds, Beats(Wing)),
    (Kind::Mini, Neutral),
    (Kind::Mini, Station(White)),
    (Kind::Mini, Station(Navy)),
    (Kind::Mini, Station(Burgundy)),
    (Kind::Mini, Station(Graphite)),
    (Kind::Tower, Neutral),
    (Kind::Tower, Station(White)),
    (Kind::Tower, Station(Navy)),
    (Kind::Tower, Station(Burgundy)),
    (Kind::Tower, Station(Graphite)),
    (Kind::Phones, Vault),
    (Kind::Speaker, Fifine(FifineColor::Black)),
    (Kind::Speaker, Fifine(FifineColor::White)),
    (Kind::Phones, Neutral),
    (Kind::Speaker, Neutral),
];

#[test]
#[ignore = "compare the frame digests with the release reference"]
fn model_frames_vs_release() {
    if let Ok(dir) = std::env::var("TRAYPODS_FRAME_CACHE") {
        crate::library::with_cache(dir, compare)
    } else {
        compare()
    }
}

fn compare() {
    use std::{env, fmt::Write, fs};
    fn sha(data: &[u32]) -> [u8; 32] {
        use windows_sys::Win32::Security::Cryptography::*;
        let mut out = [0u8; 32];
        unsafe {
            assert!(
                BCryptHash(
                    BCRYPT_SHA256_ALG_HANDLE,
                    core::ptr::null(),
                    0,
                    data.as_ptr().cast(),
                    core::mem::size_of_val(data) as u32,
                    out.as_mut_ptr(),
                    32
                ) >= 0
            )
        }
        out
    }
    let mut rows = String::new();
    for (kind, appearance) in CASES {
        let mut count = 0;
        let mut append = |buf: &[u32]| {
            let hash = sha(buf);
            write!(&mut rows, "{kind:?}/{appearance:?}/{count} ").unwrap();
            for v in hash {
                write!(&mut rows, "{v:02x}").unwrap()
            }
            rows.push('\n');
            count += 1;
        };
        for size in [16, 22, 44, 66, 88, 154] {
            let mut data = vec![0; size * size];
            glyph(&mut data, size, kind, appearance);
            append(&data);
        }
        for size in [44, 109, 136, 163, 216, 326, 489] {
            for t in [
                0., 0.123, 0.362, 0.785, 1.257, 1.552, 2.391, 3.149, 4.475, 5.4, 6.115, 8.237,
            ] {
                for bg in [0xff202124, 0xfffdfdfd] {
                    let mut data = vec![bg; size * size];
                    render_in(&mut data, size, (0, 0, size), kind, appearance, t);
                    append(&data)
                }
            }
        }
        for i in 0..=360 {
            let size = 109;
            let mut data = vec![0xff232325; size * size];
            render_in(
                &mut data,
                size,
                (0, 0, size),
                kind,
                appearance,
                i as f32 / 60.,
            );
            append(&data)
        }
        println!("{kind:?} {appearance:?} {count} frames");
    }
    if let Some(output) = env::var_os("TRAYPODS_FRAME_LIST") {
        fs::write(output, &rows).unwrap();
    }
    assert_eq!(rows.lines().count(), 17655);
    assert_eq!(
        crate::update::hash(rows.as_bytes()).unwrap(),
        [
            92, 255, 102, 77, 108, 112, 47, 95, 200, 177, 235, 56, 223, 124, 53, 181, 112, 88, 77,
            154, 52, 234, 146, 216, 174, 85, 47, 158, 25, 37, 196, 107
        ]
    );
}

#[test]
#[ignore = "render one native preview for each verified model file"]
fn catalogue_preview() {
    let dir = std::env::var("TRAYPODS_FRAME_CACHE").unwrap();
    let out = std::path::PathBuf::from(std::env::var_os("TRAYPODS_PREVIEW").unwrap());
    let mut seen = 0;
    std::fs::create_dir_all(&out).unwrap();
    crate::library::with_cache(dir, || {
        for index in [1, 9, 10, 11, 12, 13, 14, 15, 16, 17, 19, 25, 28, 29, 32] {
            let (kind, a) = CASES[index];
            let f = Family::find(kind, a).unwrap();
            assert!(crate::library::cached(f).is_some());
            assert_eq!(seen & f.bit(), 0);
            seen |= f.bit();
            let n = 372;
            let mut data = vec![0xffffffff; n * n];
            render_in(&mut data, n, (0, 0, n), kind, a, 5.4);
            let bytes: Vec<u8> = data.into_iter().flat_map(u32::to_le_bytes).collect();
            std::fs::write(out.join(format!("{}.bgra", f.slug())), bytes).unwrap();
        }
    });
    assert_eq!(seen.count_ones() as usize, Family::ALL.len());
}
