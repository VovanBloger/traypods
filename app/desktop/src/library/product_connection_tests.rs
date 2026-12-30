//! These tests use the real app event path and an offscreen UI. Never change
//! the Windows output, open the user's settings or talk to a peripheral.
use super::*;
use crate::library::{
    products::{self, Item},
    tests::Lab,
};
use std::{
    fs,
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};
const SELECTED: &str = "sony-wh-1000xm5";
const JBL: &str = "jbl-charge-5";
const MIC: &str = "hyperx-quadcast-s";
static TRACE: Mutex<Vec<(&'static str, usize, u128)>> = Mutex::new(Vec::new());
fn online(item: Item) -> Option<Vec<u8>> {
    let worker = std::env::var("TRAYPODS_PACK_WORKER").ok()?;
    let t = Instant::now();
    let data = products::fetch_from(&worker, item);
    TRACE.lock().unwrap().push((
        item.id,
        data.as_ref().map_or(0, Vec::len),
        t.elapsed().as_millis(),
    ));
    data
}
fn clear(lab: &Lab) {
    for id in [SELECTED, JBL, MIC] {
        let p = Path::new(&lab.cache).join(format!("{id}.traypods"));
        if p.exists() {
            fs::remove_file(p).unwrap()
        }
    }
}
fn empty() -> Vec<Device> {
    let mut ds = station_fixture();
    for d in &mut ds {
        d.active = false;
        d.kind = Kind::Speaker;
        d.bluetooth = false;
        d.auxiliary = false;
    }
    ds[0].name = "WH-1000XM5".into();
    ds[0].kind = Kind::Phones;
    ds[1].name = "JBL Charge 5".into();
    ds[2].name = "JBL CHARGE5".into();
    ds[3].name = "HyperX QuadCast S".into();
    ds[4].name = "Studio output with a local name".into();
    ds
}
fn check(app: &mut App, lab: &Lab, what: &str, expected: &[&str], files: usize) {
    let t = Instant::now();
    let id = app.current.clone();
    for _ in 0..24 {
        app.sync_models(os::clock())
    }
    while app.models.products.busy() {
        assert!(t.elapsed() < Duration::from_secs(55));
        std::thread::sleep(Duration::from_millis(2));
        app.poll_products(os::clock())
    }
    let trace = core::mem::take(&mut *TRACE.lock().unwrap());
    println!(
        "{what} | {} ms | requests {trace:?}",
        t.elapsed().as_millis()
    );
    assert_eq!(
        trace.iter().map(|(id, _, _)| *id).collect::<Vec<_>>(),
        expected
    );
    assert!(trace.iter().all(|(_, n, _)| *n > 0));
    assert_eq!(lab.count(), files);
    assert_eq!(app.current, id);
    assert!(app.job.is_none() && app.pending.is_none());
}
#[test]
fn own_paint_wins_without_trying_the_network() {
    let mut ds = empty();
    ds[0].active = true;
    let model=crate::model_file::Model::parse("traypods 1\nname My headphones\nlocal WH-1000XM5\ncolor 000000 222222 FFFFFF 7733FF Dark\nphones 65 80 24 18\n").unwrap();
    let mut app = fixture(
        Settings {
            catalog: Box::leak(vec![model].into_boxed_slice()),
            ..Default::default()
        },
        ds,
    );
    let lab = Lab::new();
    app.models.products.lab = Some((lab.cache.clone(), |_| None));
    app.sync_models(0);
    assert!(!app.models.products.busy());
    assert_eq!(
        app.settings.look(&app.list[0]).unwrap().model.name,
        "My headphones"
    );
    assert_eq!(lab.count(), 0);
}
#[test]
#[ignore = "Opt-in real GitHub reads with simulated device connections and isolated cache"]
fn github_products() {
    let lab = Lab::new();
    let mut app = fixture(Settings::default(), empty());
    app.models.products.lab = Some((lab.cache.clone(), online));
    check(&mut app, &lab, "inactive", &[], 0);
    app.list[4].active = true;
    check(&mut app, &lab, "unknown", &[], 0);
    app.list[0].active = true;
    check(&mut app, &lab, "first stereo connection", &[SELECTED], 1);
    let chosen = app.current.clone();
    app.settings.edit(&chosen).unwrap().finish = 2;
    let look = app.settings.look(&app.list[0]).unwrap();
    assert_eq!(look.model.name, "Sony WH-1000XM5");
    assert_eq!(
        look.model.finishes[look.index as usize].label,
        "Тёмно-синий"
    );
    for island in [true, false] {
        app.ui.hide();
        app.settings.island = island;
        app.show_volume(true);
        assert_eq!(
            app.ui.popup.content.as_ref().unwrap().appearance,
            Appearance::Custom(look)
        )
    }
    app.ui.hide();
    app.device_card(&chosen, None);
    assert_eq!(
        app.ui.popup.content.as_ref().unwrap().appearance,
        Appearance::Custom(look)
    );
    let choices = app.ui.verify_color_menu(&app.list, &app.settings);
    assert_eq!(choices[0].1.len(), 4);
    app.ui.hide();
    app.list[0].active = false;
    check(&mut app, &lab, "detached", &[], 1);
    app.list[0].active = true;
    check(&mut app, &lab, "reconnect", &[], 1);
    app.list[1].active = true;
    app.list[2].active = true;
    app.list[3].active = true;
    app.current = app.list[3].id.clone();
    check(
        &mut app,
        &lab,
        "microphone monitoring output first + duplicate speakers",
        &[MIC, JBL],
        3,
    );
    assert_eq!(app.settings.downloaded.len(), 3);
    assert_eq!(
        app.settings
            .look(&app.list[1])
            .unwrap()
            .model
            .finishes
            .len(),
        7
    );
    assert_eq!(
        app.settings.look(&app.list[1]),
        app.settings.look(&app.list[2])
    );
    let saved = app.settings.reloaded();
    assert!(saved.downloaded.is_empty());
    let again = app.list.clone();
    drop(app);
    let mut app = fixture(saved, again);
    app.models.products.lab = Some((lab.cache.clone(), online));
    app.device_card(&chosen, None);
    assert!(!matches!(
        app.ui.popup.content.as_ref().unwrap().appearance,
        Appearance::Custom(_)
    ));
    check(
        &mut app,
        &lab,
        "fresh process state with disk cache",
        &[],
        3,
    );
    let restored = app.settings.look(&app.list[0]).unwrap();
    assert_eq!(restored.index, 2);
    assert_eq!(
        app.ui.popup.content.as_ref().unwrap().appearance,
        Appearance::Custom(restored)
    );
    let file = Path::new(&lab.cache).join(format!("{JBL}.traypods"));
    let mut wrong = fs::read(&file).unwrap();
    wrong[1] ^= 1;
    fs::write(&file, &wrong).unwrap();
    let mut repaired = fixture(app.settings.reloaded(), app.list.clone());
    repaired.models.products.lab = Some((lab.cache.clone(), online));
    check(&mut repaired, &lab, "one corrupt cache entry", &[JBL], 3);
    assert_eq!(repaired.settings.downloaded.len(), 3);
    assert_eq!(repaired.settings.look(&repaired.list[0]).unwrap().index, 2);
    assert!(products::by_id(JBL)
        .unwrap()
        .valid(&fs::read(&file).unwrap()));
    clear(&lab)
}
