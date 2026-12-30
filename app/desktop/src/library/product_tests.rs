use super::*;
use crate::library::tests::Lab;
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};
fn speaker(name: &str) -> Device {
    Device {
        id: "{0.0.0.00000000}.{00000000-0000-0000-0000-000000000001}".into(),
        name: name.into(),
        active: true,
        kind: Kind::Speaker,
        bluetooth: false,
        apple: None,
        auxiliary: false,
        battery: None,
    }
}
#[test]
fn compiled_entries_are_unambiguous_and_scoped_to_render_devices() {
    let mut count = 0;
    let mut names = 0;
    let mut settings = Settings::default();
    let mut queue = Pending::default();
    for line in TABLE.lines() {
        count += 1;
        let item = Item::parse(line).unwrap();
        assert_eq!(by_id(item.id), Some(item));
        for label in item.aliases.split('|') {
            assert_eq!(search(label), Some(item));
            names += 1;
            let mut d = speaker(&label.to_uppercase());
            queue.begin();
            assert!(queue.request(&settings, &d, false));
            assert_eq!(queue.wanted, [item]);
            d.active = false;
            assert!(!queue.request(&settings, &d, false));
            d.active = true;
            d.id = d.id.replacen("{0.0.0.", "{0.0.1.", 1);
            assert!(!queue.request(&settings, &d, true));
        }
    }
    assert_eq!((count, names), (140, 316));
    queue.begin();
    for name in [
        "Sony WH-1000XM5 custom",
        "USB Audio",
        "foobar",
        "Realtek(R) Audio",
        "FIFINE Microphone",
        "AirPods Max",
        "Yamaha HS5",
        "K669B",
        "FIFINE K669B",
        "Shure SM7B",
        "Sony MDR-7506",
        "Станция Мини 2",
        "station mini 4",
        "..",
        "JBL Charge",
        "Amazon Echo",
        "Echo Dot",
        "HomePod 2",
        "Apple HomePod mini",
        "Nest Mini custom",
    ] {
        assert!(!queue.request(&settings, &speaker(name), true), "{name}");
    }
    for invalid in [
        "con",
        "../unknown",
        "/",
        "..",
        "sony-wh-1000xm5.traypods",
        "https://example.invalid",
        "blue-yeti|",
        "JBL CHARGE 5",
        "",
    ] {
        assert!(by_id(invalid).is_none())
    }
    assert!(queue.wanted.is_empty());
    let d = speaker("WH-1000XM5");
    let sample="traypods 1\nname Test Device\nlocal WH-1000XM5\ncolor 232323 414141 242425 FFEEDD Black\nphones 64 83 23 16\n";
    let model = || Model::parse(sample).unwrap();
    settings.catalog = Box::leak(vec![model()].into_boxed_slice());
    assert!(!queue.request(&settings, &d, false));
    assert_eq!(settings.look(&d).unwrap().model.name, "Test Device");
    settings.catalog = Box::leak(vec![model(), model()].into_boxed_slice());
    assert!(!queue.request(&settings, &d, false));
    assert!(settings.look(&d).is_none());
}
#[test]
fn failure_backoff_and_batch_order_are_bounded() {
    let lab = Lab::new();
    let mut q = Pending::default();
    let mut s = Settings::default();
    q.lab = Some((lab.cache.clone(), |_| None));
    for _ in 0..8 {
        q.begin();
        assert!(q.request(&s, &speaker("JBL Charge5"), false));
        assert!(q.request(&s, &speaker("JBL Charge 5"), false));
        assert!(q.request(&s, &speaker("WH-1000XM5"), true));
    }
    assert_eq!(q.wanted.len(), 2);
    assert_eq!(q.wanted[0].id, "sony-wh-1000xm5");
    q.launch(0);
    let start = Instant::now();
    while q.job.is_some() {
        assert!(!q.poll(&mut s, 100));
        assert!(start.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(q.failed.len(), 2);
    q.launch(300_098);
    assert!(q.job.is_none());
    q.begin();
    q.launch(300_101);
    assert!(q.job.is_none());
    for line in TABLE.lines() {
        let i = Item::parse(line).unwrap();
        q.request(&s, &speaker(i.aliases.split('|').next().unwrap()), false);
    }
    assert_eq!(q.wanted.len(), CAP);
}
#[test]
#[ignore = "Read all reviewed models from a private test directory only"]
fn per_file_checks_match_all_published_bytes() {
    let input = std::env::var("TRAYPODS_CATALOGUE").unwrap();
    let mut n = 0;
    let mut total = 0;
    let mut finishes = 0;
    let mut multi = 0;
    let lab = Lab::new();
    let dir = Folder::open(lab.cache.clone(), true).unwrap();
    for line in TABLE.lines() {
        let i = Item::parse(line).unwrap();
        let b = fs::read(Path::new(&input).join(format!("{}.traypods", i.id))).unwrap();
        let model = i.decode(&b).unwrap();
        for name in i.aliases.split('|') {
            assert!(model.matches(name))
        }
        // Simulate a config save and restart, including every colour. The
        // selected ordinal survives replacing a local text model with a
        // downloaded model and does not depend on the device's first alias.
        let d = speaker(i.aliases.split('|').next_back().unwrap());
        let studio = Box::leak(Box::new(i.decode(&b).unwrap()));
        assert!(studio.detail.is_some());
        let head = u16::from_le_bytes([b[4], b[5]]) as usize;
        let legacy = Model::decode(&b[6..6 + head]).unwrap();
        assert!(legacy.detail.is_none());
        let current = Box::leak(vec![legacy].into_boxed_slice());
        for k in 0..model.finishes.len() {
            let mut s = Settings {
                catalog: current,
                ..Default::default()
            };
            s.discover(core::slice::from_ref(&d));
            s.edit(&d.id).unwrap().finish = k as u8;
            let previous = s.look(&d).unwrap();
            let mut restored = s.reloaded();
            restored.downloaded.push(studio);
            let after = restored.look(&d).unwrap();
            assert_eq!(previous.index, after.index);
            assert_eq!(after.index, k as u8);
            assert!(after.model.detail.is_some());
        }
        let mut bad = b.clone();
        bad[0] ^= 1;
        assert!(i.decode(&bad).is_none());
        assert!(i.decode(&b[..b.len() - 1]).is_none());
        assert!(i.ensure(&dir, |_| Some(bad.clone())).is_none());
        assert!(!Path::new(&i.path(&dir)).exists());
        assert_eq!(i.ensure(&dir, |_| Some(b.clone())).as_ref(), Some(&model));
        let target = i.path(&dir);
        assert_eq!(
            i.ensure(&dir, |_| panic!("unexpected download")).as_ref(),
            Some(&model)
        );
        fs::write(&target, bad).unwrap();
        assert!(i.ensure(&dir, |_| None).is_none());
        assert_eq!(i.ensure(&dir, |_| Some(b.clone())).as_ref(), Some(&model));
        assert_eq!(fs::read(&target).unwrap(), b);
        fs::remove_file(target).unwrap();
        n += 1;
        total += b.len();
        finishes += model.finishes.len();
        if model.finishes.len() > 1 {
            multi += 1
        }
    }
    assert_eq!(n, 140);
    println!(
        "{} checked, {} bytes, {} colorways, {} with multiple palettes",
        n, total, finishes, multi
    )
}

// Complete an in-flight request after the synthetic device has disappeared.
// A verified file may remain in the cache, but the session must not load it
// until the matching output returns. No external connection is made here.
#[test]
#[ignore = "Read one reviewed file from the catalogue staging area"]
fn disconnected_results_never_replace_a_current_device() {
    fn staged(item: Item) -> Option<Vec<u8>> {
        fs::read(
            Path::new(&std::env::var("TRAYPODS_CATALOGUE").ok()?)
                .join(format!("{}.traypods", item.id)),
        )
        .ok()
    }
    fn drain(q: &mut Pending, settings: &mut Settings) -> usize {
        let t = Instant::now();
        let mut changed = 0;
        while q.busy() {
            assert!(t.elapsed() < Duration::from_secs(5));
            changed += q.poll(settings, 100) as usize;
            std::thread::sleep(Duration::from_millis(2));
        }
        changed
    }
    let lab = Lab::new();
    let mut settings = Settings::default();
    let mut q = Pending {
        lab: Some((lab.cache.clone(), staged)),
        ..Pending::default()
    };
    let first = speaker("JBL Charge 5");
    let second = speaker("Sony WH-1000XM5");
    assert!(q.request(&settings, &first, true));
    q.launch(0);
    q.begin();
    assert!(q.request(&settings, &second, true));
    assert_eq!(drain(&mut q, &mut settings), 1);
    assert_eq!(settings.downloaded.len(), 1);
    assert_eq!(settings.look(&second).unwrap().model.name, second.name);
    assert!(settings.look(&first).is_none());
    assert_eq!(lab.count(), 2);
    q.lab = Some((lab.cache.clone(), |_| None));
    q.begin();
    assert!(q.request(&settings, &first, true));
    q.launch(101);
    assert_eq!(drain(&mut q, &mut settings), 1);
    assert_eq!(settings.downloaded.len(), 2);
    assert!(settings.look(&first).is_some());
    for _ in 0..128 {
        q.begin();
        assert!(q.request(&settings, &first, true));
        q.launch(200);
        assert!(!q.busy());
    }
    assert_eq!(settings.downloaded.len(), 2);
    for id in ["jbl-charge-5", "sony-wh-1000xm5"] {
        fs::remove_file(Path::new(&lab.cache).join(format!("{id}.traypods"))).unwrap()
    }
}

// A mesh can change without changing the byte length or any display names.
// Both revisions must decode. Only the reviewed digest can make the cache current.
#[test]
#[ignore = "Requires the original Sony files from 0.1.16 and the reviewed catalogue"]
fn same_size_sony_revision_preserves_colors_and_replaces_old_geometry() {
    let old = std::env::var("TRAYPODS_XM_BASELINE").unwrap();
    let new = std::env::var("TRAYPODS_CATALOGUE").unwrap();
    let lab = Lab::new();
    let dir = Folder::open(lab.cache.clone(), true).unwrap();
    for id in ["sony-wh-1000xm4", "sony-wh-1000xm5", "sony-wh-1000xm6"] {
        let item = by_id(id).unwrap();
        let file = format!("{id}.traypods");
        let stale = fs::read(Path::new(&old).join(&file)).unwrap();
        let current = fs::read(Path::new(&new).join(&file)).unwrap();
        assert_eq!(stale.len(), current.len());
        let previous = Model::decode(&stale).unwrap();
        let replacement = item.decode(&current).unwrap();
        assert_eq!(previous.aliases, replacement.aliases);
        assert_eq!(previous.finishes, replacement.finishes);
        assert!(!item.valid(&stale));
        let cache = item.path(&dir);
        fs::write(&cache, &stale).unwrap();
        assert!(item.ensure(&dir, |_| None).is_none());
        assert_eq!(fs::read(&cache).unwrap(), stale);
        let got = item.ensure(&dir, |_| Some(current.clone())).unwrap();
        assert_eq!(got, replacement);
        assert_eq!(fs::read(&cache).unwrap(), current);
        let again = item.ensure(&dir, |_| panic!("already current")).unwrap();
        assert_eq!(again, got);
    }
}
