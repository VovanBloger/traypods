//! Kill only a child copy of this synthetic test executable, never the
//! installer. The parent reconstructs state from two independent files.
//! Each test process creates a new directory, without reusing an old path.
use super::*;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
};
const CUT: &str = "TRAYPODS_LAB_CUT_AFTER";
const JOURNAL: &str = "receipt.test";
const WORLD: &str = "objects.test";
const EXIT: i32 = 73;
const WRITES: usize = 1 + 7 * 2 + 1 + 1 + 7 + 1;
const CHECKPOINTS: usize = WRITES + 7 * 2;
fn folder(pid: u32) -> PathBuf {
    env::temp_dir().join(format!("TrayPods-crash-stand-{pid}"))
}
fn replace(dir: &Path, name: &str, bytes: &[u8]) {
    let tmp = dir.join("stage.test");
    let mut f = fs::File::create_new(&tmp).unwrap();
    f.write_all(bytes).unwrap();
    f.sync_all().unwrap();
    drop(f);
    fs::rename(tmp, dir.join(name)).unwrap();
}

struct Durable {
    inner: Sim,
    dir: PathBuf,
    remaining: usize,
}
impl Durable {
    fn cut(&mut self) {
        self.remaining -= 1;
        if self.remaining == 0 {
            // Skip normal unwinding, including any would-be rollback.
            process::exit(EXIT);
        }
    }
    fn objects(&mut self) {
        let mut bytes = [0u8; 7];
        for (dst, n) in bytes.iter_mut().zip(self.inner.state) {
            *dst = n.try_into().unwrap();
        }
        replace(&self.dir, WORLD, &bytes);
        self.cut();
    }
}
impl Machine for Durable {
    fn read(&self) -> Res<Option<Receipt>> {
        self.inner.read()
    }
    fn write(&mut self, old: Option<Receipt>, new: Option<Receipt>) -> Res<()> {
        self.inner.write(old, new)?;
        if let Some(raw) = self.inner.raw {
            replace(&self.dir, JOURNAL, &raw);
        } else {
            fs::remove_file(self.dir.join(JOURNAL)).unwrap();
        }
        self.cut();
        Ok(())
    }
    fn preflight(&self, e: &Enrollment) -> Res<()> {
        self.inner.preflight(e)
    }
    fn apply(
        &mut self,
        r: &Receipt,
        s: Step,
        p: Option<&Package>,
        plan: &[u8],
    ) -> Res<Option<u32>> {
        let a = self.inner.apply(r, s, p, plan)?;
        self.objects();
        Ok(a)
    }
    fn undo(&mut self, r: &Receipt, s: Step) -> Res<()> {
        self.inner.undo(r, s)?;
        self.objects();
        Ok(())
    }
    fn healthy(&self, r: &Receipt) -> Res<()> {
        self.inner.healthy(r)
    }
}
#[test]
fn synthetic_child() {
    let Some(s) = env::var_os(CUT) else {
        return;
    };
    let remaining: usize = s.to_str().unwrap().parse().unwrap();
    assert!((1..=CHECKPOINTS).contains(&remaining));
    let dir = folder(process::id());
    fs::create_dir(&dir).unwrap();
    replace(&dir, WORLD, &[0; 7]);
    let mut io = Durable {
        inner: Sim::default(),
        dir,
        remaining,
    };
    assert_eq!(
        engine::install(&mut io, package(), PLAN, ID),
        Ok(Outcome::Installed)
    );
    assert_eq!(engine::remove(&mut io), Ok(Outcome::Removed));
    panic!("child missed checkpoint");
}
#[test]
fn abrupt_process_exit_at_all_39_boundaries() {
    assert_eq!(CHECKPOINTS, 39);
    let exe = env::current_exe().unwrap();
    let mut held = Vec::new();
    for cut in 1..=CHECKPOINTS {
        let mut child = Command::new(&exe)
            .args([
                "--exact",
                "bench::tests::crash::synthetic_child",
                "--test-threads=1",
            ])
            .env(CUT, cut.to_string())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let dir = folder(child.id());
        assert_eq!(child.wait().unwrap().code(), Some(EXIT), "cut {cut}");
        let objects = dir.join(WORLD);
        let bytes: [u8; 7] = fs::read(&objects).unwrap().try_into().unwrap();
        let path = dir.join(JOURNAL);
        let raw = match fs::read(&path) {
            Ok(bytes) => Some(bytes.try_into().unwrap()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => panic!("cut {cut}: {e}"),
        };
        let mut reboot = Sim {
            raw,
            state: bytes.map(u128::from),
            ..Sim::default()
        };
        let result = reboot.take().unwrap();
        if result == Outcome::Pending(Fault::UnknownOwner) {
            let r = reboot.read().unwrap().unwrap();
            let affected = STEPS[r.count as usize - 1];
            assert!(r.incomplete && affected.driver().is_some());
            held.push(affected);
            assert_eq!(reboot.take(), Ok(result));
            assert_eq!(reboot.state, bytes.map(u128::from));
        } else {
            assert!(matches!(
                result,
                Outcome::Recovered | Outcome::Removed | Outcome::Absent
            ));
            assert!(reboot.clean(), "cut {cut}, unexpected remnants");
            assert_eq!(reboot.take(), Ok(Outcome::Absent));
        }
        fs::remove_file(objects).unwrap();
        if raw.is_some() {
            fs::remove_file(path).unwrap()
        }
        fs::remove_dir(dir).unwrap();
    }
    assert_eq!(held, [Step::Filter, Step::Controller]);
}
