//! Device catalogue. No JSON parser or third party runtime. Only
//! the exact, reviewed names and SHA-256 pins of eligible outputs are linked.
//! The user-authored local catalogue always takes precedence.
use super::{Folder, EPOCH};
use crate::{
    devices::{Device, Kind},
    model_file::{Model, FILE_LIMIT as LIMIT},
    os,
    prefs::Settings,
    update,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::sync::atomic::Ordering;

const TABLE: &str = include_str!("devices.txt");
const CAP: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) id: &'static str,
    pub(crate) size: usize,
    digest: [u8; 32],
    aliases: &'static str,
}
impl Item {
    fn parse(line: &'static str) -> Option<Self> {
        let mut fields = line.splitn(4, '|');
        let id = fields.next()?;
        if id.is_empty()
            || id.len() > 79
            || !id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return None;
        }
        let size = fields.next()?.parse().ok()?;
        if !(1..=LIMIT).contains(&size) {
            return None;
        }
        Some(Self {
            id,
            size,
            digest: update::unhex(fields.next()?)?,
            aliases: fields.next()?,
        })
    }
    pub(crate) fn valid(self, data: &[u8]) -> bool {
        data.len() == self.size && update::hash(data) == Some(self.digest)
    }
    fn decode(self, data: &[u8]) -> Option<Model> {
        if !self.valid(data) {
            return None;
        }
        let model = Model::decode(data).ok()?;
        if model.local.is_some()
            || !self
                .aliases
                .split('|')
                .eq(model.aliases.iter().map(String::as_str))
        {
            return None;
        }
        Some(model)
    }
    fn path(self, folder: &Folder) -> String {
        format!("{}\\{}.traypods", folder.path, self.id)
    }
    fn ensure(self, dir: &Folder, fetch: impl FnOnce(Self) -> Option<Vec<u8>>) -> Option<Model> {
        let path = self.path(dir);
        if let Some(model) = dir
            .read_exact(&path, self.size)
            .and_then(|data| self.decode(&data))
        {
            return Some(model);
        }
        let data = fetch(self)?;
        let model = self.decode(&data)?;
        // A verified picture can still serve the current session on a
        // read-only medium. Never replace a file unless decoding succeeded.
        let _ = dir.commit(&path, &data);
        Some(model)
    }
}
#[cfg(any(test, not(feature = "models-local")))]
pub(crate) fn by_id(id: &str) -> Option<Item> {
    Item::parse(
        TABLE
            .lines()
            .find(|line| line.split_once('|').is_some_and(|(key, _)| key == id))?,
    )
}
pub(super) fn cached(dir: &Folder, mut save: impl FnMut(&str, &[u8]) -> Option<()>) -> Option<()> {
    for item in TABLE.lines().filter_map(Item::parse) {
        if let Some(data) = dir
            .read_exact(&item.path(dir), item.size)
            .filter(|data| item.valid(data))
        {
            save(&format!("{}.traypods", item.id), &data)?;
        }
    }
    Some(())
}

fn search(key: &str) -> Option<Item> {
    let mut matches = TABLE
        .lines()
        .filter(|line| line.split('|').skip(3).any(|name| name == key));
    let first = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Item::parse(first)
}
fn available(s: &Settings, d: &Device) -> Option<String> {
    if !matches!(d.kind, Kind::Phones | Kind::Speaker)
        || d.apple.is_some()
        || d.vault_white()
        || !d.id.starts_with("{0.0.0.00000000}.{")
        || d.name.len() > 320
    {
        return None;
    }
    let key = d.name.to_lowercase();
    // Ambiguous local matches intentionally suppress automatic selection.
    (!s.catalog.iter().any(|m| m.matches(&key))).then_some(key)
}
pub(crate) fn loaded(s: &Settings, d: &Device) -> Option<&'static Model> {
    if s.downloaded.is_empty() {
        return None;
    }
    let key = available(s, d)?;
    s.downloaded.iter().copied().find(|m| m.matches(&key))
}
pub(crate) fn fetch_from(exe: &str, item: Item) -> Option<Vec<u8>> {
    let token = format!("device:{}", item.id);
    crate::child::Child::request(exe, &["--model-data", &token], &os::Stop::new(15_000)?)
}
#[cfg(test)]
type LabSource = (String, fn(Item) -> Option<Vec<u8>>);

#[derive(Default)]
pub(crate) struct Pending {
    wanted: Vec<Item>,
    job: Option<(Item, os::Task<Option<Model>>)>,
    failed: Vec<(&'static str, u64)>,
    #[cfg(test)]
    pub(crate) lab: Option<LabSource>,
}
impl Pending {
    #[cfg(test)]
    pub(crate) fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub(crate) fn begin(&mut self) {
        self.wanted.clear()
    }
    pub(crate) fn request(&mut self, settings: &Settings, d: &Device, focus: bool) -> bool {
        if !d.active || settings.downloaded.len() >= CAP {
            return false;
        }
        let Some(key) = available(settings, d) else {
            return false;
        };
        if settings.downloaded.iter().any(|m| m.matches(&key)) {
            return true;
        }
        let Some(item) = search(&key) else {
            return false;
        };
        if let Some(index) = self
            .wanted
            .iter()
            .position(|candidate| candidate.id == item.id)
        {
            if focus {
                self.wanted.swap(0, index)
            }
            return true;
        }
        if self.wanted.len() + settings.downloaded.len() >= CAP {
            return false;
        }
        if focus {
            self.wanted.insert(0, item)
        } else {
            self.wanted.push(item)
        }
        true
    }
    pub(crate) fn launch(&mut self, now: u64) {
        if self.job.is_some() || self.wanted.is_empty() {
            return;
        }
        self.failed.retain(|(_, retry)| *retry > now);
        let Some(&item) = self
            .wanted
            .iter()
            .find(|item| !self.failed.iter().any(|(id, _)| *id == item.id))
        else {
            return;
        };
        #[cfg(test)]
        let Some((root, fetch)) = self.lab.clone() else {
            return;
        };
        let task = os::Task::spawn(move || {
            #[cfg(not(test))]
            let root = os::app_path("Models")?;
            #[cfg(not(test))]
            let fetch = |i| fetch_from(&os::executable()?, i);
            let dir = Folder::open(root, true)?;
            item.ensure(&dir, fetch)
        });
        if let Some(task) = task {
            self.job = Some((item, task))
        } else {
            self.failed.push((item.id, now.saturating_add(60_000)))
        }
    }
    pub(crate) fn poll(&mut self, s: &mut Settings, now: u64) -> bool {
        if self.job.as_ref().is_some_and(|(_, task)| !task.done()) {
            return false;
        }
        let mut changed = false;
        if let Some((item, task)) = self.job.take() {
            let candidate = task.join(0).flatten();
            if let Some(model) = candidate {
                if self.wanted.iter().any(|w| w.id == item.id)
                    && s.downloaded.len() < CAP
                    && !s.downloaded.iter().any(|m| m.name == model.name)
                {
                    // As for catalog::startup, a displayed card can outlive the
                    // endpoint. Keep a single immutable copy per product for
                    // the process lifetime, never one per colour or connection.
                    s.downloaded.push(Box::leak(Box::new(model)));
                    EPOCH.fetch_add(1, Ordering::Release);
                    changed = true;
                }
                self.wanted.retain(|r| r.id != item.id);
            } else {
                self.failed.push((item.id, now.saturating_add(300_000)))
            }
        }
        self.launch(now);
        changed
    }
}
#[cfg(test)]
#[path = "product_tests.rs"]
mod tests;
