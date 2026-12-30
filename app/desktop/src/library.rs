//! Data-only model catalogue. Exact sizes and SHA-256 digests ship inside
//! the binary. A downloaded name, URL or script is never trusted.
use crate::{mesh::Family, os, update};
use alloc::{string::String, vec::Vec};
use core::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};
pub(crate) mod compression;
#[cfg(feature = "device-catalog")]
pub(crate) mod products;
#[cfg(test)]
pub(crate) mod tests;

// Same bound as Child::request. Larger models need a new format review.
pub(crate) const MAX_SIZE: usize = 64 * 1024;
const FILES: [(usize, [u8; 32]); Family::ALL.len()] = include!("library/fingerprints.rs");
static EPOCH: AtomicU32 = AtomicU32::new(0);
static MISSING: AtomicU32 = AtomicU32::new(0);
pub(crate) fn epoch() -> u32 {
    EPOCH.load(Ordering::Acquire)
}
pub(crate) fn filename(f: Family, digest: &[u8; 32]) -> String {
    let hash = u64::from_be_bytes(digest[..8].try_into().unwrap());
    format!("{}-{hash:016x}.tpmesh", f.slug())
}
fn name(f: Family) -> String {
    filename(f, &FILES[f as usize].1)
}
pub(crate) fn verified(f: Family, data: &[u8]) -> bool {
    let (len, digest) = FILES[f as usize];
    len != 0 && len <= MAX_SIZE && len == data.len() && update::hash(data) == Some(digest)
}

// Open the cache directory itself without following a junction. Holding
// this handle without FILE_SHARE_DELETE pins it during a read or commit.
struct Folder {
    path: String,
    _dir: os::Handle,
}
const SKIP: u32 = FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE;
fn info(h: &os::Handle) -> Option<BY_HANDLE_FILE_INFORMATION> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(h.0, &mut info) } == 0
        || info.dwFileAttributes & SKIP != 0
    {
        return None;
    }
    Some(info)
}
impl Folder {
    fn open(path: String, create: bool) -> Option<Self> {
        let bytes = path.as_bytes();
        if bytes.len() < 4
            || bytes[1] != b':'
            || bytes[2] != b'\\'
            || !bytes[0].is_ascii_alphabetic()
        {
            return None;
        }
        let root = os::wide(&path[..3]);
        // Local fixed, removable, or RAM drive. Avoid blocking the UI on a network path.
        if !matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3 | 6) {
            return None;
        }
        let dir = os::wide(&path);
        unsafe {
            if create
                && CreateDirectoryW(dir.as_ptr(), core::ptr::null()) == 0
                && GetLastError() != ERROR_ALREADY_EXISTS
            {
                return None;
            }
            let h = os::Handle::from(CreateFileW(
                dir.as_ptr(),
                FILE_READ_ATTRIBUTES,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                core::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                core::ptr::null_mut(),
            ))?;
            if info(&h)?.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0 {
                return None;
            }
            Some(Self { path, _dir: h })
        }
    }
    fn path(&self, f: Family) -> String {
        format!("{}\\{}", self.path, name(f))
    }
    fn read(&self, f: Family) -> Option<Vec<u8>> {
        self.read_exact(&self.path(f), FILES[f as usize].0)
    }
    fn read_exact(&self, verified_name: &str, n: usize) -> Option<Vec<u8>> {
        let path = os::wide(verified_name);
        if !(1..=MAX_SIZE).contains(&n) {
            return None;
        }
        unsafe {
            let h = os::Handle::from(CreateFileW(
                path.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_DELETE,
                core::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT,
                core::ptr::null_mut(),
            ))?;
            let s = info(&h)?;
            if s.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0
                || s.nFileSizeHigh != 0
                || s.nFileSizeLow as usize != n
            {
                return None;
            }
            let mut buf = vec![0u8; n];
            let mut got = 0;
            if ReadFile(
                h.0,
                buf.as_mut_ptr(),
                n as u32,
                &mut got,
                core::ptr::null_mut(),
            ) == 0
                || got as usize != n
            {
                return None;
            }
            Some(buf)
        }
    }
    fn verified(&self, f: Family) -> Option<Vec<u8>> {
        self.read(f).filter(|data| verified(f, data))
    }
    fn save(&self, f: Family, data: &[u8]) -> bool {
        if !verified(f, data) {
            return false;
        }
        self.commit(&self.path(f), data)
    }
    // The caller must first verify the payload and derive the path from
    // known catalogue fields. The open folder handle guards both operations.
    fn commit(&self, path: &str, data: &[u8]) -> bool {
        let file = os::wide(path);
        let tmp = os::wide(&format!(
            "{}.{}-{}.tmp",
            path,
            unsafe { windows_sys::Win32::System::Threading::GetCurrentProcessId() },
            os::clock()
        ));
        unsafe {
            let attr = GetFileAttributesW(file.as_ptr());
            if attr != INVALID_FILE_ATTRIBUTES
                && attr & (SKIP | FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_READONLY) != 0
            {
                return false;
            }
            let Some(h) = os::Handle::from(CreateFileW(
                tmp.as_ptr(),
                GENERIC_WRITE,
                0,
                core::ptr::null(),
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL,
                core::ptr::null_mut(),
            )) else {
                return false;
            };
            let mut wrote = 0;
            let ok = WriteFile(
                h.0,
                data.as_ptr(),
                data.len() as u32,
                &mut wrote,
                core::ptr::null_mut(),
            ) != 0
                && wrote as usize == data.len()
                && FlushFileBuffers(h.0) != 0;
            drop(h);
            // A partial transfer must never appear as a valid cache hit.
            if !ok
                || MoveFileExW(
                    tmp.as_ptr(),
                    file.as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                ) == 0
            {
                DeleteFileW(tmp.as_ptr());
                return false;
            }
        }
        true
    }
}
#[derive(Debug, PartialEq, Eq)]
enum State {
    Hit,
    Installed,
    Miss,
}
fn ensure(dir: &Folder, f: Family, fetch: impl FnOnce(Family) -> Option<Vec<u8>>) -> State {
    if dir.verified(f).is_some() {
        return State::Hit;
    }
    if fetch(f).is_some_and(|bytes| dir.save(f, &bytes)) {
        EPOCH.fetch_add(1, Ordering::Release);
        State::Installed
    } else {
        State::Miss
    }
}

#[cfg(test)]
std::thread_local! {
    static TEST_DIRECTORY: std::cell::RefCell<Option<String>> = const{ std::cell::RefCell::new(None) };
}
#[cfg(test)]
pub(crate) fn with_cache<T>(path: String, body: impl FnOnce() -> T) -> T {
    struct Restore(Option<String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_DIRECTORY.set(self.0.take())
        }
    }
    let _restore = Restore(TEST_DIRECTORY.replace(Some(path)));
    body()
}
pub(crate) fn cached(f: Family) -> Option<Vec<u8>> {
    #[cfg(test)]
    let Some(path) = TEST_DIRECTORY.with_borrow(Clone::clone) else {
        return compression::decode(crate::mesh::test_file(f));
    };
    #[cfg(not(test))]
    let path = os::app_path("Models")?;
    let loaded = Folder::open(path, false)
        .and_then(|dir| dir.verified(f))
        .and_then(|bytes| compression::decode(&bytes));
    if loaded.is_none() {
        MISSING.fetch_or(f.bit(), Ordering::Relaxed);
    }
    loaded
}

// Transfer only catalogue entries that still match this build. The cache
// can be missing, stale or damaged. Never walk or copy arbitrary subtrees.
pub(crate) fn visit_cache(
    root: String,
    mut save: impl FnMut(&str, &[u8]) -> Option<()>,
) -> Option<()> {
    if let Some(dir) = Folder::open(root, false) {
        for family in Family::ALL {
            if let Some(data) = dir.verified(family) {
                save(&name(family), &data)?;
            }
        }
        #[cfg(feature = "device-catalog")]
        products::cached(&dir, save)?;
    }
    Some(())
}

// Read-only preview of the local catalogue. Opening the sample picker must
// not populate the cache with the entire collection.
#[cfg(all(feature = "models-local", not(test)))]
pub(crate) fn preview(f: Family) -> Option<Vec<u8>> {
    let file = Folder::open(os::app_path(r"MockOrigin\v1")?, false)?.verified(f)?;
    compression::decode(&file)
}

// GitHub is a static, untrusted file host. No update manifests, version
// numbers, Windows names, device addresses or model scripts are accepted.
#[cfg(not(test))]
pub(crate) fn send(slug: &str) -> bool {
    #[cfg(all(feature = "device-catalog", not(feature = "models-local")))]
    if let Some(id) = slug.strip_prefix("device:") {
        let Some(item) = products::by_id(id) else {
            return false;
        };
        return update::send_bytes(|| {
            let data = update::download_product(item)?;
            item.valid(&data).then_some(data)
        });
    }
    let Some(f) = Family::ALL.into_iter().find(|f| f.slug() == slug) else {
        return false;
    };
    update::send_bytes(|| {
        #[cfg(feature = "models-local")]
        let bytes = Folder::open(os::app_path(r"MockOrigin\v1")?, false)?.read(f)?;
        #[cfg(not(feature = "models-local"))]
        let bytes = update::download_model(&name(f), FILES[f as usize].0)?;
        verified(f, &bytes).then_some(bytes)
    })
}

// Like the update check, the network stack lives only in a short-lived
// helper. The tray never inherits the HTTP or TLS working set.
#[cfg(not(test))]
fn fetch(f: Family) -> Option<Vec<u8>> {
    fetch_from(&os::executable()?, f)
}
fn fetch_from(exe: &str, f: Family) -> Option<Vec<u8>> {
    crate::child::Child::request(exe, &["--model-data", f.slug()], &os::Stop::new(15000)?)
}

impl Family {
    pub(crate) fn bit(self) -> u32 {
        1u32 << (self as u8)
    }
}

#[derive(Default)]
struct ResultSet {
    failed: u32,
    installed: u32,
}
fn obtain(
    todo: u32,
    first: u32,
    root: Option<String>,
    fetch: impl Fn(Family) -> Option<Vec<u8>>,
) -> ResultSet {
    let mut result = ResultSet {
        failed: todo,
        installed: 0,
    };
    let Some(dir) = root.and_then(|dir| Folder::open(dir, true)) else {
        return result;
    };
    for group in [todo & first, todo & !first] {
        for f in Family::ALL {
            let bit = f.bit();
            if group & bit == 0 {
                continue;
            }
            match ensure(&dir, f, &fetch) {
                State::Miss => continue,
                State::Hit => {}
                State::Installed => result.installed |= bit,
            }
            result.failed &= !bit;
        }
    }
    result
}

#[cfg(test)]
type TestFetch = fn(Family) -> Option<Vec<u8>>;

// One finite job per burst, no permanent thread, no server polling.
// Do not refetch a disconnected endpoint or retry every animation frame.
#[derive(Default)]
pub(crate) struct Queue {
    #[cfg(feature = "device-catalog")]
    pub(crate) products: products::Pending,
    active: u32,
    queued: u32,
    urgent: u32,
    busy: u32,
    failed: u32,
    retry_at: u64,
    task: Option<os::Task<ResultSet>>,
    #[cfg(test)]
    root: Option<String>,
    #[cfg(test)]
    origin: Option<String>,
    #[cfg(test)]
    request: Option<TestFetch>,
}
impl Queue {
    pub(crate) fn sync(&mut self, active: u32, priority: u32, now: u64) {
        let fresh = active & !self.active;
        self.active = active;
        self.failed &= active;
        self.queued = (self.queued | fresh) & active & !self.busy;
        self.urgent = priority & active;
        self.launch(now);
    }
    fn launch(&mut self, now: u64) {
        if self.busy != 0 {
            return;
        }
        if now >= self.retry_at {
            self.queued |= self.failed & self.active
        }
        let todo = self.queued;
        if todo == 0 {
            return;
        }
        self.queued = 0;
        let first = self.urgent;
        #[cfg(test)]
        let (root, origin, request) = (self.root.clone(), self.origin.clone(), self.request);
        #[cfg(test)]
        if root.is_none() {
            return;
        }
        self.task = os::Task::spawn(move || {
            #[cfg(not(test))]
            let root = os::app_path("Models");
            #[cfg(test)]
            let fetch = |f| match request {
                Some(get) => get(f),
                None => Folder::open(origin.clone()?, false)?.read(f),
            };
            obtain(todo, first, root, fetch)
        });
        if self.task.is_some() {
            self.busy = todo;
            self.failed &= !todo;
        } else {
            self.failed |= todo;
            self.retry_at = now.saturating_add(60_000)
        }
    }
    pub(crate) fn poll(&mut self, now: u64) -> u32 {
        let mut added = 0;
        // Repair files deleted while still connected on the next visible
        // request, without a directory watcher or bypassing offline backoff.
        self.queued |= MISSING.swap(0, Ordering::Relaxed) & self.active & !self.busy & !self.failed;
        if self.task.as_ref().is_some_and(os::Task::done) {
            let result = self
                .task
                .take()
                .and_then(|t| t.join(0))
                .unwrap_or(ResultSet {
                    failed: self.busy,
                    installed: 0,
                });
            added = result.installed;
            self.failed |= result.failed & self.active;
            self.busy = 0;
            if result.failed != 0 {
                self.retry_at = now.saturating_add(300_000)
            }
        }
        self.launch(now);
        added
    }
}
