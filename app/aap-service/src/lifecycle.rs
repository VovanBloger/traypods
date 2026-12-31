//! SCM callback -> supervisor. The callback does no PnP or I/O work.
//! A suspend immediately followed by resume must invalidate the old epoch.
use core::sync::atomic::{AtomicU32, Ordering};
const EXIT: u32 = 1;
const ASLEEP: u32 = 2;
const EPOCH: u32 = 4;
pub struct Intent(AtomicU32);
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum State {
    Exit,
    Asleep,
    Ready(u32),
}
#[derive(Debug, Copy, Clone)]
pub enum Notice {
    Stop,
    Suspend,
    Resume,
}
impl Intent {
    pub const fn new() -> Self {
        Self(AtomicU32::new(0))
    }
    pub fn notify(&self, n: Notice) -> bool {
        self.0
            .try_update(Ordering::AcqRel, Ordering::Acquire, |prev| {
                if prev & EXIT != 0 {
                    return None;
                }
                match n {
                    Notice::Stop => Some(EXIT),
                    Notice::Suspend if prev & ASLEEP == 0 => {
                        Some(prev.wrapping_add(EPOCH) | ASLEEP)
                    }
                    Notice::Resume if prev & ASLEEP != 0 => Some(prev & !ASLEEP),
                    _ => None,
                }
            })
            .is_ok()
    }
    pub fn state(&self) -> State {
        let word = self.0.load(Ordering::Acquire);
        if word & EXIT != 0 {
            State::Exit
        } else if word & ASLEEP != 0 {
            State::Asleep
        } else {
            State::Ready(word / EPOCH)
        }
    }
}

// Enforce restart after a crash, no command, reboot or infinite loop.
// On an intentional stop SCM must never re-arm the bridge automatically.
#[cfg(any(test, feature = "windows-service"))]
pub fn recovery_policy(auto_start: bool, on_returned_error: bool, actions: &[(i32, u32)]) -> bool {
    auto_start
        && !on_returned_error
        && (2..=5).contains(&actions.len())
        && actions.last().is_some_and(|v| v.0 == 0)
        && actions[..actions.len() - 1]
            .iter()
            .all(|&(op, delay)| op == 1 && (1000..=60000).contains(&delay))
}
