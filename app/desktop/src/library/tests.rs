use super::*;
use crate::mesh::{test_file, Family::*};
use std::{
    cell::Cell,
    fs,
    path::PathBuf,
    sync::atomic::AtomicU32,
    time::{Duration, Instant},
};

pub(crate) struct Lab {
    base: PathBuf,
    pub(crate) cache: String,
    pub(crate) origin: String,
}
impl Lab {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let tag = NEXT.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().canonicalize().unwrap();
        // Canonicalization on Windows may add the extended path prefix.
        let normal = base.to_str().unwrap().trim_start_matches(r"\\?\");
        let base = PathBuf::from(normal).join(format!(
            "TrayPods Модели {}-{}-{tag}",
            std::process::id(),
            os::clock()
        ));
        fs::create_dir(&base).unwrap();
        let cache = base.join("Models").to_str().unwrap().to_string();
        let origin = base.join("MockOrigin").to_str().unwrap().to_string();
        fs::create_dir(&origin).unwrap();
        Self {
            base,
            cache,
            origin,
        }
    }
    pub(crate) fn stock(&self, f: Family) {
        fs::write(self.source(f), test_file(f)).unwrap()
    }
    pub(crate) fn source(&self, f: Family) -> PathBuf {
        PathBuf::from(&self.origin).join(name(f))
    }
    pub(crate) fn file(&self, f: Family) -> PathBuf {
        PathBuf::from(&self.cache).join(name(f))
    }
    pub(crate) fn queue(&self) -> Queue {
        Queue {
            root: Some(self.cache.clone()),
            origin: Some(self.origin.clone()),
            ..Queue::default()
        }
    }
    pub(crate) fn count(&self) -> usize {
        fs::read_dir(&self.cache).map_or(0, |files| files.count())
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        // No recursive cleanup or walking unknown directories.
        for f in Family::ALL {
            let _ = fs::remove_file(self.file(f));
            let _ = fs::remove_file(self.source(f));
        }
        let _ = fs::remove_dir(&self.cache);
        let _ = fs::remove_dir(&self.origin);
        let _ = fs::remove_dir(&self.base);
    }
}
pub(crate) fn finish(q: &mut Queue, now: u64) -> u32 {
    let start = Instant::now();
    let timeout = if q.request.is_some() { 250 } else { 8 };
    let mut result = q.poll(now);
    while q.task.is_some() {
        assert!(start.elapsed() < Duration::from_secs(timeout));
        std::thread::sleep(Duration::from_millis(2));
        result |= q.poll(now);
    }
    result
}
pub(crate) fn online(lab: &Lab) -> Queue {
    let mut q = lab.queue();
    q.request = Some(|f| {
        let worker = std::env::var("TRAYPODS_PACK_WORKER").ok()?;
        let start = Instant::now();
        let data = fetch_from(&worker, f);
        TRACE
            .lock()
            .unwrap()
            .push((f, start.elapsed(), data.as_ref().map_or(0, Vec::len)));
        data
    });
    q
}
static TRACE: std::sync::Mutex<Vec<(Family, Duration, usize)>> = std::sync::Mutex::new(Vec::new());
pub(crate) fn requests() -> Vec<(Family, Duration, usize)> {
    core::mem::take(&mut *TRACE.lock().unwrap())
}
#[test]
fn first_connected_output_first_and_zero_fetches_when_warm() {
    let lab = Lab::new();
    let mask = Vault.bit() | Fifine.bit() | Max.bit();
    let trace = std::cell::RefCell::new(Vec::new());
    let first = obtain(mask, Vault.bit(), Some(lab.cache.clone()), |id| {
        trace.borrow_mut().push(id);
        Some(test_file(id).to_vec())
    });
    assert_eq!(first.installed, mask);
    assert_eq!(first.failed, 0);
    assert_eq!(trace.into_inner(), vec![Vault, Max, Fifine]);
    assert_eq!(lab.count(), 3);
    let warm = obtain(mask, 0, Some(lab.cache.clone()), |_| {
        panic!("cached model must not request the network")
    });
    assert_eq!(warm.failed | warm.installed, 0);
}
#[test]
fn pinned_bytes_or_nothing_including_same_length_substitution() {
    let lab = Lab::new();
    let dir = Folder::open(lab.cache.clone(), true).unwrap();
    let good = test_file(Max);
    let mut changed = good.to_vec();
    changed[300] ^= 1;
    let mut long = good.to_vec();
    long.push(0);
    for bytes in [
        &[][..],
        &good[..good.len() - 1],
        &changed[..],
        &long[..],
        test_file(Vault),
    ] {
        assert!(!dir.save(Max, bytes));
        assert_eq!(lab.count(), 0);
    }
    assert!(dir.save(Max, good));
    assert!(!dir.save(Max, &changed));
    let count = Cell::new(0);
    assert_eq!(
        ensure(&dir, Max, |_| {
            count.set(count.get() + 1);
            None
        }),
        State::Hit
    );
    assert_eq!(count.get(), 0);
    fs::write(lab.file(Max), changed).unwrap();
    assert!(dir.verified(Max).is_none());
    assert_eq!(
        ensure(&dir, Max, |f| Some(test_file(f).to_vec())),
        State::Installed
    );
    assert_eq!(dir.verified(Max).unwrap(), good);
    assert_eq!(lab.count(), 1);
}
#[test]
fn connection_burst_is_coalesced_and_offline_backoff_expires() {
    let lab = Lab::new();
    lab.stock(Max);
    lab.stock(Vault);
    let mut q = lab.queue();
    let mask = Max.bit() | Vault.bit() | Fifine.bit();
    q.sync(Max.bit(), Max.bit(), 1);
    for _ in 0..40 {
        q.sync(mask, Max.bit(), 2)
    }
    assert_eq!(finish(&mut q, 20), Max.bit() | Vault.bit());
    assert_eq!(q.failed, Fifine.bit());
    lab.stock(Fifine);
    q.sync(mask, Max.bit(), 90);
    assert_eq!(finish(&mut q, 300_019), 0);
    assert!(!lab.file(Fifine).exists());
    assert_eq!(finish(&mut q, 300_020), Fifine.bit());
    assert_eq!(lab.count(), 3);
    q.sync(mask | Mini.bit(), 0, 300_021);
    assert_eq!(finish(&mut q, 300_022), 0);
    q.sync(mask, 0, 300_023);
    lab.stock(Mini);
    assert_eq!(finish(&mut q, 1_000_000), 0);
    assert!(!lab.file(Mini).exists());
}
#[test]
fn miss_while_connected_repairs_corrupt_disk_bytes_after_repaint() {
    let lab = Lab::new();
    lab.stock(Max);
    let mut q = lab.queue();
    q.sync(Max.bit(), 0, 1);
    assert_eq!(finish(&mut q, 2), Max.bit());
    fs::write(lab.file(Max), b"damaged").unwrap();
    with_cache(lab.cache.clone(), || assert!(cached(Max).is_none()));
    assert_eq!(finish(&mut q, 3), Max.bit());
    assert_eq!(fs::read(lab.file(Max)).unwrap(), test_file(Max));
}
#[test]
fn local_file_at_cache_path_is_preserved_and_download_is_skipped() {
    let lab = Lab::new();
    fs::write(&lab.cache, b"user").unwrap();
    let r = obtain(Max.bit(), 0, Some(lab.cache.clone()), |_| {
        panic!("must not request")
    });
    assert_eq!(r.failed, Max.bit());
    assert_eq!(r.installed, 0);
    assert_eq!(fs::read(&lab.cache).unwrap(), b"user");
    fs::remove_file(&lab.cache).unwrap();
    assert!(Folder::open(r"\\server\share".into(), false).is_none());
}
#[test]
fn all_models_are_bounded_unique_and_mapped_to_reviewed_names() {
    let mut seen = std::collections::HashSet::new();
    let mut mask = 0;
    for f in Family::ALL {
        assert!(seen.insert(name(f)));
        assert!(verified(f, test_file(f)));
        assert!(test_file(f).len() <= MAX_SIZE);
        assert_eq!(mask & f.bit(), 0);
        mask |= f.bit();
    }
    assert_eq!(mask.count_ones() as usize, Family::ALL.len());
}
