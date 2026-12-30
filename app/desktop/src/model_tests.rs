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
        for t in [0., 0.5, 1.2, 2.2, mesh::community::TURN_SECONDS, 4.5, 5.4] {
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

#[test]
fn flat_front_has_no_dark_triangle_at_the_last_corner() {
    let m = Model::parse("traypods 1\nname Control Mesh\ncolor A0A0A0 444444 666666 555555 Grey\nbox 1 0 0 0 145 120 56 11\n").unwrap();
    for ms in [1310, 1420, 1600, 2090, 5400] {
        let mut data = vec![0; 216 * 216];
        mesh::community::frame(&mut data, 216, m.look(0), ms as f32 / 1000., 0xffffffff);
        let mut range = (255, 0);
        for y in 90..121 {
            for x in 73..146 {
                let pixel = data[y * 216 + x] & 255;
                range = (range.0.min(pixel), range.1.max(pixel));
            }
        }
        assert!(
            range.1 - range.0 <= 2 && range.0 > 100 && range.1 < 180,
            "{ms}: {range:?}"
        );
    }
}

#[test]
#[ignore = "offline preview validation for a public folder of .traypods files"]
fn render_catalogue_from_disk() {
    use std::{fs, path::PathBuf};
    let dir = PathBuf::from(std::env::var_os("TRAYPODS_CATALOGUE").unwrap());
    let mut names = std::collections::BTreeSet::new();
    let mut devices = 0;
    let mut paints = 0;
    let mut frames = 0;
    let mut edge = 216;
    for entry in fs::read_dir(&dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("traypods") {
            continue;
        }
        assert!(
            entry.file_type().unwrap().is_file()
                && entry.metadata().unwrap().len() <= FILE_LIMIT as u64
        );
        let model = Box::leak(Box::new(Model::decode(&fs::read(&path).unwrap()).unwrap()));
        assert!(model.local.is_none());
        for alias in &model.aliases {
            assert!(names.insert(alias.clone()), "{alias}");
        }
        devices += 1;
        let mut icons = std::collections::BTreeSet::new();
        let mut product_frames = std::collections::BTreeSet::new();
        for i in 0..model.finishes.len() {
            paints += 1;
            let look = model.look(i as u8);
            for n in [22, 44, 163] {
                let mut data = vec![0; n * n];
                if n == 22 {
                    mesh::glyph(&mut data, n, Kind::Speaker, Appearance::Custom(look));
                    assert!(data.iter().any(|p| p >> 24 != 0), "{} glyph", model.name);
                    assert!(
                        icons.insert(data.clone()),
                        "unreadable finish {} / {}",
                        model.name,
                        i
                    );
                    frames += 1;
                    continue;
                }
                for t in [
                    0.0,
                    0.4,
                    mesh::community::TURN_SECONDS * 0.5,
                    mesh::community::TURN_SECONDS,
                    5.4,
                ] {
                    for bg in [0xff202126, 0xfffdfdfd] {
                        mesh::community::frame(&mut data, n, look, t, bg);
                        if n == 163 && t == mesh::community::TURN_SECONDS && bg == 0xff202126 {
                            assert!(
                                product_frames.insert(data.clone()),
                                "identical finishes {} / {}",
                                model.name,
                                i
                            );
                        }
                        let mut pixels = 0;
                        for (i, &p) in data.iter().enumerate() {
                            if p == bg {
                                continue;
                            }
                            pixels += 1;
                            let x = i % n;
                            let y = i / n;
                            edge = edge.min(x.min(n - 1 - x)).min(y.min(n - 1 - y));
                        }
                        assert!(
                            pixels > n * n / 100 && edge > 0,
                            "{} n={n} t={t} px={pixels} edge={edge}",
                            model.name
                        );
                        frames += 1;
                    }
                }
            }
        }
    }
    assert_ne!(devices, 0);
    println!("{devices} devices, {paints} finishes, {frames} glyphs and frames. Smallest edge margin {edge}px.");
}

// A minimal closed, 12-sided surface independent of the network catalogue.
fn detail_fixture() -> Vec<u8> {
    let header=b"traypods 1\nname Studio Dummy\ncolor 242424 101010 333333 113355 Dark\noval 1 0 0 0 40 56 40\n";
    let mut b = b"TPD2".to_vec();
    b.extend((header.len() as u16).to_le_bytes());
    b.extend(header);
    for x in [-680i16, 150, 1010, 1350] {
        b.extend(x.to_le_bytes())
    }
    b.extend([1, 1, 1, 0, 0, 71, 81, 91, 0, 12, 4, 0, 0, 0]);
    for (z, r) in [(-1550i16, 1i16), (-1550, 2300), (1550, 2300), (1550, 1)] {
        for v in [0, 0, z, r, 0, 0, 0, r, 0] {
            b.extend(v.to_le_bytes())
        }
        b.extend([255, 255, 0, 0, 255]);
    }
    b
}
#[test]
fn studio_payload_has_strict_bounds_and_requires_complete_v1_metadata() {
    let data = detail_fixture();
    let m = Model::decode(&data).unwrap();
    assert!(m.detail.is_some());
    assert_eq!(m.name, "Studio Dummy");
    for i in 0..data.len() {
        assert!(Model::decode(&data[..i]).is_err(), "accepted prefix {i}")
    }
    let offset = data.len() - m.detail.as_ref().unwrap().len();
    for (i, b) in [
        (1, 127),
        (3, 127),
        (4, 0),
        (7, 127),
        (8, 0),
        (8, 2),
        (9, 0),
        (10, 0),
        (12, 255),
        (16, 2),
        (17, 0),
        (17, 21),
        (18, 241),
        (19, 128),
        (21, 255),
        (23, 127),
        (40, 0),
    ] {
        let mut forged = data.clone();
        if i == 4 {
            forged[offset + 5] = 0
        }
        forged[offset + i] = b;
        assert!(Model::decode(&forged).is_err(), "bad field {i}")
    }
    for extra in [
        b"\n".as_slice(),
        b"\0",
        b"script arbitrary command",
        b"local default",
    ] {
        let mut other = data.clone();
        other.extend_from_slice(extra);
        assert!(Model::decode(&other).is_err());
    }
    assert!(Model::decode(&vec![0; FILE_LIMIT + 1]).is_err());
    let mut nested = b"TPD2".to_vec();
    nested.extend((data.len() as u16).to_le_bytes());
    nested.extend(&data);
    nested.extend(&data[offset..]);
    assert!(Model::decode(&nested).is_err());
    let mut image = vec![0xff202126; 64 * 64];
    mesh::detail::still(&mut image, 64, m.look(0), 0., 0.);
    assert!(image.iter().any(|v| *v != 0xff202126));
}
#[test]
#[ignore = "measure native card rendering for the reviewed studio files in a separate folder"]
fn profile_studio() {
    use std::{fs, path::PathBuf, time::Instant};
    let from = PathBuf::from(std::env::var_os("TRAYPODS_CATALOGUE").unwrap());
    let mut files: Vec<_> = fs::read_dir(from)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for path in files {
        if path.extension().and_then(|s| s.to_str()) != Some("traypods") {
            continue;
        }
        let file = fs::read(&path).unwrap();
        let model = Model::decode(&file).unwrap();
        if model.detail.is_none() {
            continue;
        }
        let model = Box::leak(Box::new(model));
        let mut playback = mesh::Playback::default();
        let mut p = vec![0; 216 * 216];
        let mut times = Vec::new();
        let mut margin = 216;
        let bg = 0xff202126;
        for i in 0..46 {
            let t = (i as f32) * 0.12;
            p.fill(bg);
            let start = Instant::now();
            mesh::render_cached(
                &mut p,
                216,
                (0, 0, 216),
                Kind::Speaker,
                Appearance::Custom(model.look(0)),
                t,
                &mut playback,
            );
            times.push(start.elapsed().as_micros());
            for (idx, _) in p.iter().enumerate().filter(|(_, p)| **p != bg) {
                let (x, y) = (idx % 216, idx / 216);
                margin = margin.min(x.min(y).min(215 - x).min(215 - y))
            }
        }
        times.sort_unstable();
        let hash = p
            .iter()
            .fold(0x811c9dc5u32, |h, &v| (h ^ v).wrapping_mul(0x01000193));
        println!(
            "studio\t{}\t{}\t{}\t{}\t{:08x}",
            path.file_stem().unwrap().to_str().unwrap(),
            times[23],
            times[43],
            margin,
            hash
        );
        assert!(margin > 0 && margin < 100, "invalid margins {}", model.name);
    }
}

#[test]
#[ignore = "Render the native premultiplied tray icons from the reviewed device folder"]
fn studio_icons() {
    use std::{fs, path::PathBuf};
    let from = PathBuf::from(std::env::var_os("TRAYPODS_CATALOGUE").unwrap());
    let target = PathBuf::from(std::env::var_os("TRAYPODS_PREVIEW").unwrap());
    fs::create_dir_all(&target).unwrap();
    let mut files: Vec<_> = fs::read_dir(from)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for path in files {
        if path.extension().and_then(|s| s.to_str()) != Some("traypods") {
            continue;
        }
        let model = Model::decode(&fs::read(&path).unwrap()).unwrap();
        if model.detail.is_none() {
            continue;
        }
        let model = Box::leak(Box::new(model));
        let id = path.file_stem().unwrap().to_str().unwrap();
        let mut all = Vec::new();
        for k in 0..model.finishes.len() {
            let n = 22;
            let mut p = vec![0; n * n];
            mesh::menu_glyph(
                &mut p,
                n,
                Kind::Speaker,
                Appearance::Custom(model.look(k as u8)),
            );
            let mut opaque = 0;
            for (i, rgb) in p.into_iter().enumerate() {
                let [b, g, r, a] = rgb.to_le_bytes();
                assert!(
                    b <= a && g <= a && r <= a,
                    "{id}, colour {k}, non-premultiplied pixel {i}"
                );
                if a > 224 {
                    let x = i % n;
                    let y = i / n;
                    assert!(
                        x > 0 && x < n - 1 && y > 0 && y < n - 1,
                        "clipped {id}, {i}"
                    );
                    opaque += 1;
                }
                all.extend_from_slice(&[r, g, b, a]);
            }
            assert!(opaque > 26, "sparse icon {id} ({opaque} opaque pixels)");
        }
        fs::write(target.join(format!("{id}.rgba")), all).unwrap();
    }
}
