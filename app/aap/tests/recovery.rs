//! Only a synthetic adapter. Exercises real process loss between distinct
//! journal and binding writes without touching Windows device APIs.
#![cfg(feature = "lab")]

use std::{
    env, fs,
    io::Write,
    num::NonZeroU64,
    path::PathBuf,
    process::{self, Command, Stdio},
    time::{Duration, Instant},
};
use traypods_aap::{
    guard::{Binding, Fault, GuardResult, Host, Instance, Lease, Outcome, Supervisor},
    lab::{device, id},
};

const CHILD: &str = "TRAYPODS_RECOVERY_LAB_CHILD";
const ABRUPT: i32 = 61;
const OWNED: u64 = 1729;
const SCENARIOS: [&str; 5] = ["armed", "claimed", "renewed", "restored", "disarmed"];

struct Disk {
    dir: PathBuf,
    cut: Option<&'static str>,
}
impl Disk {
    fn new(owner: u32, n: usize) -> Self {
        let dir = env::temp_dir().join(format!("traypods-mock-{}-{}", owner, n));
        Self { dir, cut: None }
    }
    fn save(&self, file: &str, bytes: &[u8]) -> GuardResult<()> {
        let pending = self.dir.join("stage");
        let mut target = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)
            .map_err(|_| Fault::Journal)?;
        target
            .write_all(bytes)
            .and_then(|()| target.sync_all())
            .map_err(|_| Fault::Journal)?;
        drop(target);
        fs::rename(pending, self.dir.join(file)).map_err(|_| Fault::Journal)
    }
    fn checkpoint(&self, at: &str) {
        if self.cut == Some(at) {
            // No Drop, panic unwinding or normal handback in the worker.
            process::exit(ABRUPT);
        }
    }
    fn lease(&self, l: Lease) -> GuardResult<()> {
        let mut bytes = Vec::from(*b"LAB1");
        for n in [
            l.target.device.get(),
            l.target.original_driver.get(),
            l.generation.get(),
            l.until,
        ] {
            bytes.extend(n.to_le_bytes());
        }
        self.save("lease", &bytes)
    }
    fn require(&self, l: Lease) -> GuardResult<()> {
        if self.record()? != Some(l) || l.target != device() {
            Err(Fault::Stale)
        } else {
            Ok(())
        }
    }
    fn cleanup(self) {
        // Only the two explicitly created regular files in our own scratch dir.
        for file in ["lease", "binding"] {
            fs::remove_file(self.dir.join(file)).unwrap();
        }
        fs::remove_dir(self.dir).unwrap();
    }
}
impl Host for Disk {
    fn record(&self) -> GuardResult<Option<Lease>> {
        let data = fs::read(self.dir.join("lease")).map_err(|_| Fault::Journal)?;
        if data == b"empty" {
            return Ok(None);
        }
        if data.len() != 36 || &data[..4] != b"LAB1" {
            return Err(Fault::Journal);
        }
        let number = |n: usize| u64::from_le_bytes(data[n..n + 8].try_into().unwrap());
        let key = |n| NonZeroU64::new(number(n)).ok_or(Fault::Journal);
        Ok(Some(Lease {
            target: Instance {
                device: key(4)?,
                original_driver: key(12)?,
            },
            generation: key(20)?,
            until: number(28),
        }))
    }
    fn binding(&self, t: Instance) -> Binding {
        if t != device() {
            return Binding::Missing;
        }
        match fs::read(self.dir.join("binding")).as_deref() {
            Ok(b"original") => Binding::Original,
            Ok(b"owned:1729") => Binding::Owned(id(OWNED)),
            Ok(b"missing") => Binding::Missing,
            _ => Binding::Other,
        }
    }
    fn arm(&mut self, l: Lease) -> GuardResult<()> {
        if self.record()?.is_some() || self.binding(l.target) != Binding::Original {
            return Err(Fault::Busy);
        }
        self.lease(l)?;
        self.checkpoint("armed");
        Ok(())
    }
    fn renew(&mut self, l: Lease, new: Lease) -> GuardResult<()> {
        self.require(l)?;
        if new.target != l.target || new.generation != l.generation || new.until <= l.until {
            return Err(Fault::Stale);
        }
        self.lease(new)?;
        self.checkpoint("renewed");
        Ok(())
    }
    fn claim(&mut self, l: Lease) -> GuardResult<()> {
        self.require(l)?;
        if l.generation != id(OWNED) || self.binding(l.target) != Binding::Original {
            return Err(Fault::Conflict);
        }
        self.save("binding", b"owned:1729")?;
        self.checkpoint("claimed");
        Ok(())
    }
    fn restore(&mut self, l: Lease) -> GuardResult<()> {
        self.require(l)?;
        if self.binding(l.target) != Binding::Owned(l.generation) {
            return Err(Fault::Conflict);
        }
        self.save("binding", b"original")?;
        self.checkpoint("restored");
        Ok(())
    }
    fn disarm(&mut self, l: Lease) -> GuardResult<()> {
        self.require(l)?;
        if self.binding(l.target) != Binding::Original {
            return Err(Fault::Verify);
        }
        self.save("lease", b"empty")?;
        self.checkpoint("disarmed");
        Ok(())
    }
}
fn worker(stage: &str) {
    let (owner, n) = stage.split_once('/').unwrap();
    let n: usize = n.parse().unwrap();
    let mut disk = Disk::new(owner.parse().unwrap(), n);
    disk.cut = Some(SCENARIOS[n]);
    let mut guard = Supervisor::default();
    let mut lease = guard.start(&mut disk, device(), id(OWNED), 1).unwrap();
    guard.heartbeat(&mut disk, &mut lease, 200).unwrap();
    guard.check(&mut disk, 3300, false).unwrap();
    panic!("missing crash point");
}
#[test]
fn worker_exit_and_fresh_recovery_at_five_boundaries() {
    if let Ok(s) = env::var(CHILD) {
        return worker(&s);
    }
    let pid = process::id();
    for (n, &stage) in SCENARIOS.iter().enumerate() {
        let mut disk = Disk::new(pid, n);
        fs::create_dir(&disk.dir).unwrap();
        disk.save("binding", b"original").unwrap();
        disk.save("lease", b"empty").unwrap();
        let mut child = Command::new(env::current_exe().unwrap());
        child
            .args([
                "--exact",
                "worker_exit_and_fresh_recovery_at_five_boundaries",
                "--test-threads=1",
            ])
            .env(CHILD, format!("{pid}/{n}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            child.creation_flags(0x0800_0000);
        }
        let mut child = child.spawn().unwrap();
        let start = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break s;
            }
            if start.elapsed() > Duration::from_secs(10) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("lab worker timeout");
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(status.code(), Some(ABRUPT), "stage {stage}");
        assert_eq!(disk.record().unwrap().is_some(), stage != "disarmed");
        assert_eq!(
            disk.binding(device()),
            if matches!(stage, "claimed" | "renewed") {
                Binding::Owned(id(OWNED))
            } else {
                Binding::Original
            }
        );
        if stage == "renewed" {
            assert_eq!(disk.record().unwrap().unwrap().until, 3200);
        }
        let mut guard = Supervisor::default();
        let expected = if stage == "disarmed" {
            Outcome::Clean
        } else {
            Outcome::Restored
        };
        assert_eq!(guard.check(&mut disk, 0, true), Ok(expected));
        assert_eq!(disk.binding(device()), Binding::Original);
        assert_eq!(guard.check(&mut disk, 1, true), Ok(Outcome::Clean));
        disk.cleanup();
    }
}

#[test]
fn truncated_journal_and_manual_binding_are_never_overwritten() {
    let mut disk = Disk::new(process::id(), 9);
    fs::create_dir(&disk.dir).unwrap();
    disk.save("binding", b"original").unwrap();
    disk.save("lease", b"empty").unwrap();
    let mut w = Supervisor::default();
    let lease = w.start(&mut disk, device(), id(OWNED), 1).unwrap();
    let data = fs::read(disk.dir.join("lease")).unwrap();
    for n in 0..data.len() {
        disk.save("lease", &data[..n]).unwrap();
        assert_eq!(w.check(&mut disk, 0, true), Err(Fault::Journal));
        assert_eq!(disk.binding(device()), Binding::Owned(id(OWNED)));
    }
    disk.lease(lease).unwrap();
    disk.save("binding", b"different owner").unwrap();
    assert_eq!(w.check(&mut disk, 0, true), Ok(Outcome::ChangedByOwner));
    assert_eq!(
        fs::read(disk.dir.join("binding")).unwrap(),
        b"different owner"
    );
    assert_eq!(disk.record().unwrap(), Some(lease));
    disk.cleanup();
}
