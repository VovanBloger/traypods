//! A mode transaction lives as long as one device's context menu. The command
//! and the live transaction must both match before the app can commit it.
use super::*;
use crate::noise::control::{Job, Reading, CHOICES};
use core::cell::Cell;

const PROBE_TIMER: usize = 8;

#[derive(Default)]
pub(in crate::ui) struct Listening {
    #[cfg(all(test, feature = "airpods-bridge-lab"))]
    pub(super) bench: core::cell::RefCell<Option<(alloc::string::String, u32)>>,
    active: Cell<Option<Probe>>,
    selected: Cell<Option<(u32, Job)>>,
}
struct Probe {
    menu: HMENU,
    base: u32,
    last: Option<Reading>,
    job: Job,
}

unsafe extern "system" fn tick(host: HWND, _: u32, _: usize, _: u32) {
    // The owner pointer exists only inside Prepared::with_owner. A stale
    // timer message cannot hold a pointer to a previous menu or job.
    let ptr = GetWindowLongPtrW(host, GWLP_USERDATA) as *const Prepared;
    if let Some(p) = ptr.as_ref() {
        p.listening.update(host);
    }
}
impl Listening {
    pub(super) unsafe fn begin(&self, host: HWND, tree: &MenuTree, options: HMENU) {
        self.selected.take();
        self.active.take();
        let Some(row) = tree.devices.iter().find(|d| d.options.0 == options) else {
            return;
        };
        let Some(target) = row.listening.as_ref() else {
            return;
        };
        let base = row.command + NOISE;
        show(options, base, None);
        #[cfg(not(test))]
        let work = Job::open(target);
        #[cfg(test)]
        let work = match tree.mode_fixture {
            #[cfg(feature = "airpods-bridge-lab")]
            Some(_) if self.bench.borrow().is_some() => {
                let (name, pid) = self.bench.take().unwrap();
                Job::bench_link(target, &name, pid)
            }
            Some(mode) => Job::simulated(target, mode, true),
            None => Job::open(target),
        };
        if let Some(job) = work {
            if SetTimer(host, PROBE_TIMER, 45, Some(tick)) != 0 {
                self.active.set(Some(Probe {
                    menu: options,
                    base,
                    last: None,
                    job,
                }));
            }
        }
    }
    pub(super) unsafe fn update(&self, host: HWND) {
        let Some(mut probe) = self.active.take() else {
            return;
        };
        let done = probe.job.done();
        let now = if done { None } else { probe.job.current() };
        if probe.last != now {
            probe.last = now;
            show(probe.menu, probe.base, now);
            let win = frame::window(probe.menu);
            if !win.is_null() {
                InvalidateRect(win, null(), 1);
            }
        }
        if done {
            KillTimer(host, PROBE_TIMER);
        } else {
            self.active.set(Some(probe));
        }
    }
    pub(super) unsafe fn end(&self, host: HWND, cmd: u32) {
        KillTimer(host, PROBE_TIMER);
        let Some(probe) = self.active.take() else {
            return;
        };
        if (probe.base..probe.base + CHOICES.len() as u32).contains(&cmd)
            && probe.last.is_some()
            && probe.job.current().is_some()
            && GetMenuState(probe.menu, cmd, MF_BYCOMMAND) & (MF_GRAYED | MF_DISABLED) == 0
        {
            self.selected.set(Some((cmd, probe.job)));
        }
    }
    pub(in crate::ui) fn claim(&self, cmd: u32) -> Option<Job> {
        let (picked, job) = self.selected.take()?;
        (cmd == picked).then_some(job)
    }
}

pub(super) unsafe fn show(menu: HMENU, base: u32, current: Option<Reading>) {
    for (i, (mode, _)) in CHOICES.iter().enumerate() {
        let key = base + i as u32;
        let enabled = if current.is_some() {
            MF_ENABLED
        } else {
            MF_GRAYED
        };
        let checked = if current == Some(Reading::Known(*mode)) {
            MF_CHECKED
        } else {
            MF_UNCHECKED
        };
        EnableMenuItem(menu, key, MF_BYCOMMAND | enabled);
        CheckMenuItem(menu, key, MF_BYCOMMAND | checked);
    }
}
