//! Real, fresh processes and real temporary files. Markers stand in for
//! Windows driver states; no registry key or device is consulted.
use super::*;
use crate::{contract::Target, os::Handle};
use std::{
    env, fs,
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    time::{Duration, Instant},
};

const CUT: &str = "TRAYPODS_SYNTHETIC_POWER_CUT";
const CODE: i32 = 73;
struct Disk {
    dir: PathBuf,
    cut: u8,
}
impl Disk {
    fn crash(&self, n: u8) {
        if self.cut == n {
            process::exit(CODE)
        }
    }
    fn write(&self, name: &str, data: &[u8]) -> Result<()> {
        let mut f = fs::File::create_new(self.dir.join(name)).map_err(|_| "fixture create")?;
        f.write_all(data)
            .and_then(|()| f.sync_all())
            .map_err(|_| "fixture flush")
    }
    fn marker(&self, key: &str) -> bool {
        self.dir.join(key).is_file()
    }
}
impl Io for Disk {
    fn submit(&mut self, op: Op, b: &[u8], _: usize) -> Result<Vec<u8>> {
        match op {
            Op::List | Op::StopRetry => Ok(b.to_vec()),
            Op::ImportOnce => Err("no live host"),
        }
    }
    fn settle(&mut self, _: &Ticket) {}
}
impl Platform for Disk {
    fn stored(&self) -> Result<Option<Vec<u8>>> {
        if self.marker("cleared") || !self.marker("journal") {
            return Ok(None);
        }
        let latest = if self.marker("returning") {
            "returning"
        } else if self.marker("live") {
            "live"
        } else {
            "journal"
        };
        fs::read(self.dir.join(latest))
            .map(Some)
            .map_err(|_| "fixture read")
    }
    fn replace(&mut self, old: Option<&[u8]>, new: Option<&[u8]>) -> Result<()> {
        if old != self.stored()?.as_deref() {
            return Err("stale fixture");
        }
        if let Some(v) = new {
            if let Some(prior) = old {
                let after = Record::parse(v)?;
                assert_eq!(Record::parse(prior)?.successor(after.phase.clone())?, after);
                let live = after.phase == crate::contract::Phase::Live;
                self.write(if live { "live" } else { "returning" }, v)?;
                self.crash(if live { 9 } else { 10 });
                return Ok(());
            }
            if self.cut == 1 {
                self.write("stage", &v[..v.len() / 2])?;
                self.crash(1);
            }
            self.write("stage", v)?;
            fs::rename(self.dir.join("stage"), self.dir.join("journal"))
                .map_err(|_| "fixture publish")?;
            self.crash(2)
        } else {
            self.write("cleared", &[])?;
            self.crash(6)
        }
        Ok(())
    }
    fn observe(&self, _: &Target) -> DriverState {
        if self.marker("returned") {
            DriverState::Original
        } else if self.marker("switch-back") {
            DriverState::BluetoothClassOnly
        } else if self.marker("claimed") {
            DriverState::Bridge
        } else if self.marker("switch") {
            DriverState::UsbClassOnly
        } else {
            DriverState::Original
        }
    }
    fn preflight(&mut self, _: &Target) -> Result<()> {
        Ok(())
    }
    fn virtual_ready(&mut self, _: &Record, _: u32, _: &Handle, _: &Handle) -> Result<()> {
        Err("no real controller")
    }
    fn confirm_exit(&self, _: &Record) -> Result<()> {
        Ok(())
    }
    fn select(&mut self, r: &Record, from: DriverState) -> Result<()> {
        if self.stored()?.as_deref() != Some(&r.pack()) || self.observe(&r.target) != from {
            return Err("fixture CAS");
        }
        if from == DriverState::Original {
            if r.target.inbox() {
                self.write("switch", &[])?;
                self.crash(7);
            }
            self.write("claimed", &[])?;
            self.crash(if r.target.inbox() { 8 } else { 3 })
        } else {
            if r.target.inbox() && !self.marker("switch-back") {
                self.write("switch-back", &[])?;
                self.crash(11);
            }
            self.write("returned", &[])?;
            self.crash(if r.target.inbox() { 12 } else { 5 })
        }
        Ok(())
    }
}
fn child(dir: &Path, cut: u8) {
    let d = Disk {
        dir: dir.into(),
        cut,
    };
    let mut p = ReturnPath::new(d, if cut > 6 { inbox::inbox() } else { record() });
    let mut s = Supervisor::default();
    let mut lease = p.start(&mut s, 0).unwrap();
    p.worker_started();
    s.heartbeat(&mut p, &mut lease, 850).unwrap();
    p.io.crash(4);
    p.worker_gone();
    p.handback(&mut s, 900).unwrap();
    panic!("missed power cut");
}
fn exercise(dir: &Path, cut: u8, name: &str) {
    let mut owner = Command::new(env::current_exe().unwrap())
        .args(["--exact", name, "--test-threads=1"])
        .current_dir(dir)
        .env(
            CUT,
            format!("{cut}/{}", dir.file_name().unwrap().to_string_lossy()),
        )
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let start = Instant::now();
    loop {
        if let Some(code) = owner.try_wait().unwrap() {
            assert_eq!(code.code(), Some(CODE), "cut={cut}");
            break;
        }
        if start.elapsed() > Duration::from_secs(10) {
            let _ = owner.kill();
            let _ = owner.wait();
            panic!("fixture timeout");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let d = Disk {
        dir: dir.into(),
        cut: 0,
    };
    assert_eq!(
        d.stored().unwrap().is_some(),
        (2..=5).contains(&cut) || cut >= 7
    );
    assert_eq!(d.marker("claimed"), (3..=6).contains(&cut) || cut >= 8);
    assert_eq!(d.marker("returned"), (5..=6).contains(&cut) || cut == 12);
    if cut >= 7 {
        assert!(d.marker("switch"));
        assert_eq!(d.marker("live"), cut >= 9);
        assert_eq!(d.marker("returning"), cut >= 10);
        assert_eq!(d.marker("switch-back"), cut >= 11);
    }
    let d = recovery::replay(d).unwrap();
    assert_eq!(d.observe(&record().target), DriverState::Original);
    assert_eq!(d.marker("returned"), cut >= 3);
    assert!(recovery::replay(d).unwrap().stored().unwrap().is_none());
}
struct Owned(PathBuf);
impl Drop for Owned {
    fn drop(&mut self) {
        for key in [
            "stage",
            "journal",
            "claimed",
            "returned",
            "cleared",
            "switch",
            "switch-back",
            "live",
            "returning",
        ] {
            let _ = fs::remove_file(self.0.join(key));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
#[test]
fn abrupt_loss_at_twelve_commit_boundaries() {
    if let Ok(signal) = env::var(CUT) {
        let wd = env::current_dir().unwrap();
        let (i, name) = signal.split_once('/').unwrap();
        assert!(name.starts_with("traypods-test-synthetic-") && wd.file_name().unwrap() == name);
        child(&wd, i.parse().unwrap());
        return;
    }
    let current = std::thread::current();
    let name = current.name().unwrap();
    for i in 1..=12 {
        let nonce = u64::from_le_bytes(os::random().unwrap());
        let path = env::temp_dir().join(format!("traypods-test-synthetic-{nonce:016x}"));
        fs::create_dir(&path).unwrap();
        let owner = Owned(path);
        exercise(&owner.0, i, name);
        let path = owner.0.clone();
        drop(owner);
        assert!(!path.exists());
    }
}
