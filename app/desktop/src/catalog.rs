//! One bounded, read-only directory scan at launch. No watcher or background work.
use crate::{
    devices::{Device, Kind},
    model_file::{Look, Model, FILE_LIMIT as LIMIT},
    models::{Appearance, FifineColor},
    os,
    prefs::Settings,
};
use alloc::{boxed::Box, vec::Vec};
use core::ptr::null_mut;
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};
const MAX_FILES: usize = 32;
const SKIP: u32 = FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE;

struct Search(HANDLE);
impl Drop for Search {
    fn drop(&mut self) {
        unsafe {
            FindClose(self.0);
        }
    }
}

fn read(path: &[u16]) -> Option<Vec<u8>> {
    // Do not follow a file that was replaced by a reparse point after enumeration.
    unsafe {
        let h = os::Handle::from(CreateFileW(
            path.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ,
            core::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        ))?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        if GetFileInformationByHandle(h.0, &mut info) == 0
            || info.dwFileAttributes & SKIP != 0
            || info.nFileSizeHigh != 0
            || info.nFileSizeLow == 0
            || info.nFileSizeLow > LIMIT as u32
        {
            return None;
        }
        let mut data = vec![0; info.nFileSizeLow as usize];
        let mut n = 0;
        if ReadFile(
            h.0,
            data.as_mut_ptr(),
            info.nFileSizeLow,
            &mut n,
            null_mut(),
        ) == 0
            || n != info.nFileSizeLow
        {
            return None;
        }
        Some(data)
    }
}

// The same scan determines what the tray loads and what a folder change carries over.
pub(crate) fn visit(
    dir: &str,
    mut accept: impl FnMut(&[u16], Model, &[u8]) -> Option<()>,
) -> Option<()> {
    if dir.starts_with(r"\\") || dir.as_bytes().get(1) != Some(&b':') {
        return None;
    }
    let mut path = os::wide(dir);
    path.pop();
    path.push(b'\\' as u16);
    let cut = path.len();
    path.extend("*.traypods\0".encode_utf16());
    let mut item = WIN32_FIND_DATAW::default();
    let handle = unsafe { FindFirstFileW(path.as_ptr(), &mut item) };
    if handle == INVALID_HANDLE_VALUE {
        return (unsafe { GetLastError() } == ERROR_FILE_NOT_FOUND).then_some(());
    }
    let find = Search(handle);
    let mut complete = true;
    for _ in 0..MAX_FILES {
        if item.dwFileAttributes & SKIP == 0
            && item.nFileSizeHigh == 0
            && (1..=LIMIT as u32).contains(&item.nFileSizeLow)
        {
            path.truncate(cut);
            path.extend_from_slice(&item.cFileName);
            if let Some(bytes) = read(&path) {
                if let Ok(m) = Model::decode(&bytes) {
                    accept(&item.cFileName, m, &bytes)?;
                }
            } else {
                // Keep loading other models. A move must not silently omit a
                // valid local file currently locked by an editor.
                complete = false;
            }
        }
        if unsafe { FindNextFileW(find.0, &mut item) } == 0 {
            return (complete && unsafe { GetLastError() } == ERROR_NO_MORE_FILES).then_some(());
        }
    }
    complete.then_some(())
}

fn list(dir: &str) -> Vec<Model> {
    let mut models = Vec::new();
    let _ = visit(dir, |_, model, _| {
        models.push(model);
        Some(())
    });
    models
}

pub fn startup() -> &'static [Model] {
    // Called exactly once in the normal process. Cards and transient menu
    // glyphs can copy a small borrow. The immutable catalog lives until exit.
    let Some(path) = os::app_path("") else {
        return &[];
    };
    Box::leak(list(path.trim_end_matches('\\')).into_boxed_slice())
}

pub fn find<'a>(catalog: &'a [Model], d: &Device) -> Option<&'a Model> {
    if catalog.is_empty()
        || !matches!(d.kind, Kind::Phones | Kind::Speaker)
        || d.apple.is_some()
        || d.vault_white()
    {
        return None;
    }
    let key = d.name.to_lowercase();
    let mut matches = catalog.iter().filter(|m| m.matches(&key));
    let first = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(first)
}
impl Settings {
    // One choice for the tray, device card, volume overlay and preview.
    // Keep an explicitly installed .traypods model ahead of the USB fallback.
    pub fn product_appearance(&self, d: &Device) -> Appearance {
        if let Some(look) = self.look(d) {
            Appearance::Custom(look)
        } else if let Some(color) = self.station_color(d) {
            Appearance::Station(color)
        } else if d.fifine() {
            let index = self.rule(&d.id).map_or(0, |r| r.finish as usize);
            Appearance::Fifine(
                FifineColor::ALL
                    .get(index)
                    .copied()
                    .unwrap_or(FifineColor::Black),
            )
        } else if d.kind == Kind::Phones && d.apple.is_none() && d.vault_white() {
            Appearance::Vault
        } else {
            Appearance::Neutral
        }
    }

    pub fn look(&self, d: &Device) -> Option<Look<'static>> {
        let local = find(self.catalog, d);
        #[cfg(feature = "device-catalog")]
        let local = local.or_else(|| crate::library::products::loaded(self, d));
        let model = local?;
        Some(model.look(self.rule(&d.id).map_or(0, |r| r.finish)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use std::fs;
    const SAMPLE: &str = include_str!("../../examples/studio-4.traypods");
    fn device(name: &str) -> Device {
        Device {
            id: "{0.0.0.00000000}.{cccccccc-bbbb-aaaa-1111-123456789012}".to_string(),
            name: name.to_string(),
            kind: Kind::Speaker,
            active: true,
            bluetooth: false,
            apple: None,
            auxiliary: false,
            battery: None,
        }
    }
    #[test]
    fn exact_names_keep_existing_profiles_and_ignore_ambiguity() {
        let mut d = device("North STUDIO 4 usb");
        let mut ms = vec![Model::parse(SAMPLE).unwrap()];
        assert!(find(&ms, &d).is_some());
        d.bluetooth = true;
        d.kind = Kind::Phones;
        assert!(find(&ms, &d).is_some());
        d.apple = Some(0x200a);
        assert!(find(&ms, &d).is_none());
        d.apple = None;
        for kind in [Kind::Max, Kind::Buds, Kind::Mini, Kind::Tower] {
            d.kind = kind;
            assert!(find(&ms, &d).is_none());
        }
        assert!(find(&ms, &device("North Studio 40")).is_none());
        ms.push(Model::parse(SAMPLE).unwrap());
        assert!(find(&ms, &device("North Studio 4")).is_none());
    }
    #[test]
    fn bounded_scan_ignores_bad_data_and_does_not_require_subdirectories() {
        let dir = std::env::temp_dir().join(format!(
            "traypods-catalog-test-{}-{}",
            std::process::id(),
            os::clock()
        ));
        fs::create_dir(&dir).unwrap();
        let dir_str = dir.to_str().unwrap();
        assert!(list(dir_str).is_empty());
        for (name, bytes) in [
            ("example.traypods", SAMPLE.as_bytes()),
            ("other.traypods.txt", SAMPLE.as_bytes()),
            ("invalid.traypods", &[0xff, 0xff][..]),
            ("empty.traypods", &[][..]),
            ("large.traypods", &[0; LIMIT + 1][..]),
        ] {
            fs::write(dir.join(name), bytes).unwrap()
        }
        let mut all = list(dir_str);
        assert_eq!(all.len(), 1);
        assert_eq!(all.pop().unwrap(), Model::parse(SAMPLE).unwrap());
        for entry in fs::read_dir(&dir).unwrap() {
            fs::remove_file(entry.unwrap().path()).unwrap()
        }
        fs::remove_dir(dir).unwrap();
    }
}
