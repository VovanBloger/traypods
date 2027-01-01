//! Transient reading for the visible Max card. An optional, independent
//! context-menu transaction can submit one selected listening mode.
use crate::{
    devices::{Device, Kind},
    models::AirPods,
    os::{Stop, Task},
};
use alloc::sync::Arc;
use core::sync::atomic::{AtomicU8, Ordering};

#[cfg(feature = "airpods-controls")]
pub(crate) mod control;
mod windows;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    Off = 1,
    Cancel = 2,
    Transparent = 3,
}
impl Mode {
    fn decode(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Off),
            2 => Some(Self::Cancel),
            3 => Some(Self::Transparent),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => tr!(Standard),
            Self::Cancel => tr!(NoiseCancel),
            Self::Transparent => tr!(Transparency),
        }
    }
}

// No raw packet API for the writer. Only open a session and subscribe to reports.
#[derive(Clone, Copy)]
enum Subscribe {
    Hello,
    Notifications,
}
impl Subscribe {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Hello => &[0, 0, 4, 0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            Self::Notifications => &[4, 0, 4, 0, 15, 0, 255, 255, 255, 255],
        }
    }
}

#[derive(Default)]
struct Slot(AtomicU8);
impl Slot {
    fn current(&self) -> Option<Mode> {
        Mode::decode(self.0.load(Ordering::Relaxed))
    }
    fn clear(&self) {
        self.0.store(0, Ordering::Relaxed)
    }
    fn report(&self, packet: &[u8]) {
        // An unrelated event has no effect. An unrecognized mode invalidates
        // the prior indication, even if the new value isn't supported here.
        if let Some(rest) = packet.strip_prefix(&[4, 0, 4, 0, 9, 0, 13]) {
            let value = match rest {
                [value, 0, 0, 0] => *value,
                _ => 0,
            };
            self.0.store(value, Ordering::Relaxed)
        }
    }
}

pub fn supports(d: &Device) -> bool {
    d.active
        && d.bluetooth
        && !d.auxiliary
        && d.kind == Kind::Max
        && d.apple
            .and_then(AirPods::from_pid)
            .is_some_and(|a| a.over_ear())
}

pub struct Watch {
    stop: Stop,
    slot: Arc<Slot>,
}
impl Watch {
    pub fn open(d: &Device) -> Option<Self> {
        if !supports(d) || !windows::present() {
            return None;
        }
        let id = d.id.clone();
        let pid = d.apple?;
        let stop = Stop::new(6500)?;
        let slot = Arc::new(Slot::default());
        let watch = Self {
            stop: stop.clone(),
            slot: slot.clone(),
        };
        // A dropped Task only releases the thread handle. The worker owns its
        // data and cannot publish into a subsequent popup.
        Task::spawn(move || {
            let _ = windows::observe(&id, pid, &stop, &slot);
            slot.clear();
        })?;
        Some(watch)
    }
    pub fn current(&self) -> Option<Mode> {
        if self.stop.stopped() {
            None
        } else {
            self.slot.current()
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.cancel()
    }
}

#[cfg(test)]
mod tests;
