//! Exercise the same active endpoint selection as App::refresh. No routing.
use super::*;
use crate::{
    library::tests::{finish, Lab},
    mesh::Family,
};
#[test]
fn connection_only_requests_matching_geometry_and_keeps_local_models() {
    let lab = Lab::new();
    for f in Family::ALL {
        lab.stock(f)
    }
    let mut ds = station_fixture();
    ds[0].name = "ARDOR GAMING Vault White".into();
    ds[0].bluetooth = false;
    ds[1].kind = Kind::Max;
    ds[1].apple = Some(0x200a);
    ds[1].name = "AirPods Max".into();
    ds[1].active = false;
    ds[2].kind = Kind::Tower;
    ds[3].name = "fifine  Microphone".into();
    ds[3].kind = Kind::Speaker;
    ds[3].bluetooth = false;
    ds[4].kind = Kind::Speaker;
    ds[4].bluetooth = false;
    ds[4].name = "North Studio 4 USB".into();
    let config = Settings {
        catalog: Box::leak(
            vec![crate::model_file::Model::parse(include_str!(
                "../../../examples/studio-4.traypods"
            ))
            .unwrap()]
            .into_boxed_slice(),
        ),
        ..Settings::default()
    };
    let mut app = fixture(config, ds);
    let selected = app.current.clone();
    app.models = lab.queue();
    app.sync_models(0);
    assert_eq!(
        finish(&mut app.models, 1),
        Family::Vault.bit() | Family::Fifine.bit()
    );
    assert_eq!(lab.count(), 2);
    assert!(app.settings.look(&app.list[4]).is_some());
    assert!(!lab.file(Family::Monitor).exists());
    app.list[1].active = true;
    app.sync_models(10);
    assert_eq!(finish(&mut app.models, 11), Family::Max.bit());
    app.list[1].active = false;
    app.sync_models(22);
    std::fs::remove_file(lab.source(Family::Max)).unwrap();
    app.list[1].active = true;
    app.sync_models(30);
    assert_eq!(finish(&mut app.models, 32), 0);
    assert_eq!(lab.count(), 3);
    assert_eq!(app.current, selected);
    assert!(app.ui.popup.content.is_none());
}
#[test]
#[ignore = "read-only Windows output list, local models only, no audio changes"]
fn active_outputs_with_local_catalogue() {
    use crate::audio::{Endpoint, System};
    let _com = audio::Apartment::enter().unwrap();
    let before = System.defaults().unwrap();
    let ds = devices::list().unwrap();
    assert!(!ds.is_empty());
    let lab = Lab::new();
    for f in Family::ALL {
        lab.stock(f)
    }
    let mut app = fixture(Settings::default(), ds);
    app.current = before[0].clone();
    app.models = lab.queue();
    app.sync_models(0);
    let added = finish(&mut app.models, 1);
    let mut expected = 0;
    for d in &app.list {
        if let Some(f) = Family::find(d.kind, app.appearance(d)) {
            if d.active {
                expected |= f.bit();
            }
            println!(
                "{} active={} selected={}",
                f.slug(),
                d.active,
                d.id == before[0]
            );
        }
    }
    assert_eq!(added, expected);
    assert_eq!(lab.count(), expected.count_ones() as usize);
    let mut bytes = 0;
    for f in Family::ALL {
        if f.bit() & added != 0 {
            bytes += std::fs::metadata(lab.file(f)).unwrap().len();
        }
        std::fs::remove_file(lab.source(f)).unwrap();
    }
    app.models = lab.queue();
    app.sync_models(2);
    assert_eq!(finish(&mut app.models, 3), 0);
    assert_eq!(System.defaults().unwrap(), before);
    println!(
        "model files: {} total {} bytes, output roles unchanged",
        lab.count(),
        bytes
    );
}

#[test]
#[ignore = "opt-in GitHub downloads via TRAYPODS_PACK_WORKER, read-only Windows audio"]
fn online_connections() {
    use crate::audio::{Endpoint, System};
    use crate::library::{
        self,
        tests::{online, requests},
    };
    use std::{fs, time::Instant};
    assert!(std::path::Path::new(&std::env::var("TRAYPODS_PACK_WORKER").unwrap()).is_file());
    let _com = audio::Apartment::enter().unwrap();
    let before = System.defaults().unwrap();
    let ds = devices::list().unwrap();
    let mut app = fixture(Settings::default(), ds);
    app.current = before[0].clone();
    let mut expected = 0u32;
    let mut focused = None;
    for d in &app.list {
        if let Some(f) = Family::find(d.kind, app.appearance(d)) {
            if d.active {
                expected |= f.bit();
                if d.id == app.current {
                    focused = Some(f)
                }
            }
            println!(
                "Windows {} active={} selected={}",
                f.slug(),
                d.active,
                d.id == app.current
            );
        }
    }
    fn check(app: &mut App, lab: &Lab, label: &str, mask: u32, first: Option<Family>) {
        let now = os::clock();
        let t = Instant::now();
        for _ in 0..24 {
            app.sync_models(now)
        }
        let installed = finish(&mut app.models, now + 1);
        let trace = requests();
        let mut seen = 0;
        for &(f, d, size) in &trace {
            println!("  {} {} bytes in {} ms", f.slug(), size, d.as_millis());
            assert!(size > 0);
            assert_eq!(seen & f.bit(), 0, "duplicate network request");
            seen |= f.bit();
        }
        println!(
            "{label} | {} requests | {} bytes | {} ms | {} files",
            trace.len(),
            trace.iter().map(|t| t.2).sum::<usize>(),
            t.elapsed().as_millis(),
            lab.count()
        );
        assert_eq!(seen, mask);
        assert_eq!(installed, mask);
        if let Some(f) = first {
            assert_eq!(trace.first().map(|e| e.0), Some(f))
        }
        library::with_cache(lab.cache.clone(), || {
            for f in Family::ALL {
                if lab.file(f).exists() {
                    assert!(library::verified(f, &fs::read(lab.file(f)).unwrap()));
                    assert!(library::cached(f).is_some());
                } else {
                    assert_eq!(f.bit() & mask, 0)
                }
            }
        });
        assert!(app.ui.popup.content.is_none());
    }
    let lab = Lab::new();
    assert_eq!(lab.count(), 0);
    app.models = online(&lab);
    check(&mut app, &lab, "current cold", expected, focused);
    assert_eq!(lab.count(), expected.count_ones() as usize);
    app.models = online(&lab);
    check(&mut app, &lab, "current restart", 0, None);
    let mut ds = station_fixture();
    ds.truncate(3);
    for d in &mut ds {
        d.active = false;
    }
    ds[0].name = "AirPods Max".into();
    ds[0].kind = Kind::Max;
    ds[0].apple = Some(0x200a);
    ds[1].kind = Kind::Tower;
    ds[1].name = "Станция Макс".into();
    ds[2].name = "Станция Макс".into();
    let sim = Lab::new();
    let mut app = fixture(Settings::default(), ds);
    app.models = online(&sim);
    check(&mut app, &sim, "paired inactive", 0, None);
    app.list[0].active = true;
    check(
        &mut app,
        &sim,
        "AirPods Max connected",
        Family::Max.bit(),
        Some(Family::Max),
    );
    let mtime = fs::metadata(sim.file(Family::Max))
        .unwrap()
        .modified()
        .unwrap();
    app.list[0].active = false;
    check(&mut app, &sim, "disconnected", 0, None);
    app.list[0].active = true;
    check(&mut app, &sim, "AirPods Max reconnected", 0, None);
    assert_eq!(
        fs::metadata(sim.file(Family::Max))
            .unwrap()
            .modified()
            .unwrap(),
        mtime
    );
    app.list[1].active = true;
    check(
        &mut app,
        &sim,
        "Station Max connected",
        Family::Tower.bit(),
        Some(Family::Tower),
    );
    app.list[2].active = true;
    check(&mut app, &sim, "second endpoint same family", 0, None);
    let path = sim.file(Family::Max);
    let mut damaged = fs::read(&path).unwrap();
    damaged[320] ^= 1;
    fs::write(path, &damaged).unwrap();
    library::with_cache(sim.cache.clone(), || {
        assert!(library::cached(Family::Max).is_none())
    });
    check(
        &mut app,
        &sim,
        "same length tampering repaired",
        Family::Max.bit(),
        Some(Family::Max),
    );
    assert_eq!(sim.count(), 2);
    assert_eq!(System.defaults().unwrap(), before);
    println!("Windows default output roles unchanged");
}
