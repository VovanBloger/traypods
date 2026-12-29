use super::*;
use crate::{devices::Kind, mesh, models::Appearance};

const EXAMPLES: [&str; 5] = [
    include_str!("../../examples/studio-4.traypods"),
    include_str!("../../examples/arc-one.traypods"),
    include_str!("../../examples/dot-air.traypods"),
    include_str!("../../examples/twin-eight.traypods"),
    include_str!("../../examples/pulse.traypods"),
];

#[test]
fn same_examples_work_as_text_on_windows() {
    for doc in EXAMPLES {
        let model = Model::parse(doc).unwrap();
        assert!(model.matches(&model.name.to_lowercase()));
        assert!(!model.matches("headphones"));
        assert!(model.finishes.len() >= 2);
        assert_eq!(model.look(250).index, 0);
        let win = format!(
            "\u{feff}{}",
            doc.replace("\r\n", "\n").replace('\n', "\r\n")
        );
        assert_eq!(Model::parse(&win).unwrap(), model);
    }
    let user = Model::parse(&format!(
        "{}local Моя акустика 2 (Realtek(R) Audio)\n",
        EXAMPLES[0]
    ))
    .unwrap();
    assert!(user.matches("моя акустика 2 (realtek(r) audio)"));
    assert!(!user.matches("north studio 4"));
    let jack = Model::parse(&format!(
        "{}local Динамики (Realtek(R) Audio)\n",
        EXAMPLES[0]
    ))
    .unwrap();
    assert!(jack.matches("динамики (realtek(r) audio)"));
    assert!(!jack.matches("наушники (realtek(r) audio)"));
    assert!(Model::parse(EXAMPLES[0])
        .unwrap()
        .matches("north studio 4 usb"));
}

#[test]
fn malformed_or_executable_input_is_never_a_model() {
    let first = EXAMPLES[0];
    assert_eq!(Model::parse(""), Err((1, Issue::Version)));
    assert!(Model::parse(&first.replace("pods 1", "pods 2")).is_err());
    assert_eq!(Model::parse(&"A".repeat(LIMIT + 1)), Err((0, Issue::Size)));
    assert_eq!(
        Model::parse("traypods 1\nname North 9"),
        Err((0, Issue::Incomplete))
    );
    for extra in [
        "url https://example.org",
        "texture c:\\test.png",
        "include file.rs",
        "effect blur",
        "name Other Model",
        "match NORTH STUDIO 4",
        "local Home 5\nlocal Home 7",
        "match Realtek(R) Audio",
        "match Speakers",
        "match наушники",
        "match USB Audio Device",
        "match AirPods Max",
        "match Jack <img>",
        "match A\u{202e}pple",
        "match Name\u{0000}A",
        "match A\tB",
        "match <svg>",
        "match **",
        "match https://example.org",
        "color 111 123456 000000 111111 Wrong",
        "color 000000 000000 123456 GG1234 Bad",
        "color 111111 222222 333333 444444 Графит",
        "color 282D39 4B5362 151821 DCB879 Duplicate",
        "box 1 0 0 0 50 42 -1 0",
        "box 1 0 0 0 50 42 64 22",
        "box 1 0 0 0 50 42 64",
        "oval 5 0 0 0 1 2 3",
        "driver 0 0 0 0 30",
        "driver 1 0 0 0 3 0",
        "driver 1 0 0 0 0",
        "rod 1 0 0 0 0 0 0 12",
        "rod 2 0 0 0 1 1 1 15",
        "cylinder 1 0 0 0 10 30 100000000000000000",
        "box 2 0 0 0 5 5 5 NaN",
        "oval 2 0 0 0 .5 30 12",
        "oval 2 0 0 0 50\t30 12",
        "phones 65 77 21 26\nbuds 27 44 21",
    ] {
        assert!(
            Model::parse(&format!("{first}\n{extra}")).is_err(),
            "accepted {extra:?}"
        );
    }
}

#[test]
fn geometry_cost_is_bounded() {
    let mut text = "traypods 1\nname Unit Test\n".to_string();
    for i in 0..FINISHES {
        text += &format!("color {i:06x} 223344 223344 778899 Test {i}\n")
    }
    for _ in 0..PIECES {
        text += "driver 2 0 0 0 70\n"
    }
    let m = Model::parse(&text).unwrap();
    assert_eq!(m.parts.len(), PIECES);
    assert_eq!(m.finishes.len(), FINISHES);
    for extra in [
        "color 990000 888888 777777 666666 Extra",
        "oval 1 0 0 0 50 40 30",
    ] {
        assert_eq!(
            Model::parse(&(text.clone() + extra)).unwrap_err().1,
            Issue::Count
        )
    }
    let with_aliases = (1..=6)
        .map(|i| format!("match USB Test {i}\n"))
        .collect::<String>();
    let text = text + &with_aliases;
    assert!(Model::parse(&text).is_ok());
    assert_eq!(
        Model::parse(&(text + "match USB Test 7")).unwrap_err().1,
        Issue::Count
    );
}

#[test]
fn real_card_and_studio_match_and_never_overflow() {
    for (i, doc) in EXAMPLES.iter().enumerate() {
        let model = Box::leak(Box::new(Model::parse(doc).unwrap()));
        let kind = if i == 1 { Kind::Phones } else { Kind::Speaker };
        let bg = 0xfffafafd;
        let n = 140;
        let mut first = vec![bg; n * n];
        for t in [0., 0.5, 1.2, 2.2, 3.14, 4.5, 5.4] {
            let mut pixels = vec![bg; n * n];
            mesh::render_in(
                &mut pixels,
                n,
                (0, 0, n),
                kind,
                Appearance::Custom(model.look(0)),
                t,
            );
            let mut studio = vec![0; n * n];
            mesh::community::frame(&mut studio, n, model.look(0), t, bg);
            assert!(studio == pixels, "{i}, {t}: renderers differ");
            assert!(pixels.iter().filter(|p| **p != bg).count() > n * n / 14);
            for j in 0..n {
                for index in [j, n * (n - 1) + j, j * n, (j + 1) * n - 1] {
                    assert_eq!(pixels[index], bg, "edge {i} {t}")
                }
            }
            if t == 0. {
                first = pixels
            } else {
                assert!(first != pixels)
            }
        }
        let mut icons = [[0; 24 * 24]; 2];
        for (color, pixels) in icons.iter_mut().enumerate() {
            mesh::glyph(
                pixels,
                24,
                kind,
                Appearance::Custom(model.look(color as u8)),
            );
            assert!(pixels.iter().any(|p| *p != 0));
        }
        assert!(icons[0] != icons[1]);
    }
}

#[test]
fn parser_does_not_panic_on_broken_utf8_boundaries_or_mutations() {
    let seed = EXAMPLES[0];
    for i in 0..seed.len() {
        if !seed.is_char_boundary(i) {
            continue;
        }
        let _ = Model::parse(&seed[..i]);
        for token in ["-32768", "💻", "\0", "\n", "32769", "  "] {
            let mut doc = seed.to_string();
            doc.insert_str(i, token);
            let _ = Model::parse(&doc);
        }
    }
}

#[test]
#[ignore = "optional cross-check against preview/check.mjs"]
fn cross_platform_frames() {
    let path = std::path::PathBuf::from(std::env::var_os("TRAYPODS_PREVIEW").unwrap());
    for (i, doc) in EXAMPLES.iter().enumerate() {
        let model = Model::parse(doc).unwrap();
        for (j, t) in [540u32, 1850, 3412, 5400].into_iter().enumerate() {
            let mut scene = vec![0; 216 * 216];
            mesh::community::frame(
                &mut scene,
                216,
                model.look((j % 2) as u8),
                t as f32 / 1000.,
                0xfffafafd,
            );
            let data = scene
                .iter()
                .flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8, 255])
                .collect::<Vec<_>>();
            std::fs::write(path.join(format!("model-{i}-{j}.rgba")), data).unwrap();
        }
    }
}
