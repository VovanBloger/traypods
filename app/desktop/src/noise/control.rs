//! Optional right-click controls for one connected Apple stereo endpoint.
//! The menu prepares a read. Only the selected mode can release the single
//! write, and the same endpoint must still be active when the worker does so.
use super::{windows, Mode};
use crate::{
    audio::{Apartment, Endpoint, System},
    devices::{self, Device, Kind},
    models::AirPods,
    os::{Stop, Task},
};
use alloc::{string::String, sync::Arc};
use core::{
    ptr::null,
    sync::atomic::{AtomicU8, Ordering},
};
use windows_sys::Win32::System::IO::DeviceIoControl;

#[cfg(feature = "airpods-bridge")]
mod bridge;
mod stream;
mod wpods;

pub(crate) const CHOICES: [(Mode, crate::i18n::Key); 3] = [
    (Mode::Off, crate::i18n::Key::Off),
    (Mode::Transparent, crate::i18n::Key::Transparency),
    (Mode::Cancel, crate::i18n::Key::NoiseCancel),
];

/// Adaptive is a real reading on some models. We never set it or display
/// a check mark beside one of the other three modes in that case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    Known(Mode),
    Adaptive,
}
impl Reading {
    fn decode(byte: u8) -> Option<Self> {
        if byte == 4 {
            Some(Self::Adaptive)
        } else {
            Mode::decode(byte).map(Self::Known)
        }
    }
    fn code(self) -> u8 {
        match self {
            Self::Known(m) => m as u8,
            Self::Adaptive => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Provider {
    Profile,
    Magic,
    #[cfg(feature = "airpods-bridge")]
    Bridge(u32),
    WPods,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Target {
    id: String,
    pid: u16,
    // Pin both the transport and the Bluetooth address at menu creation.
    binding: Option<(Provider, u64)>,
}
impl Target {
    fn eligible(d: &Device) -> Option<u16> {
        if !d.active || !d.bluetooth || d.auxiliary {
            return None;
        }
        let pid = d.apple?;
        let kind = match AirPods::from_pid(pid)? {
            AirPods::Max | AirPods::MaxUsb | AirPods::Max2 => Kind::Max,
            AirPods::Pro | AirPods::Pro2 | AirPods::Pro2Usb | AirPods::Pro3 | AirPods::FourAnc => {
                Kind::Buds
            }
            _ => return None,
        };
        (kind == d.kind).then_some(pid)
    }
    pub(crate) fn new(d: &Device) -> Option<Self> {
        Some(Self {
            pid: Self::eligible(d)?,
            id: d.id.clone(),
            binding: None,
        })
    }
    pub(crate) fn matches(&self, d: &Device) -> bool {
        self.id == d.id && Self::eligible(d) == Some(self.pid)
    }
    fn address(&self) -> Option<u64> {
        if !System.active(&self.id) {
            return None;
        }
        windows::stereo_address(&devices::node_id(&self.id), self.pid)
    }
    /// The opt-in bridge only looks up a running owner. No service control.
    pub(crate) fn offered(d: &Device) -> Option<Self> {
        let mut target = Self::new(d)?;
        let own = windows::has_driver();
        let magic = windows::present();
        let pipe = wpods::advertised();
        #[cfg(feature = "airpods-bridge")]
        let ours = wpods::bridge_owner().map(Provider::Bridge);
        #[cfg(not(feature = "airpods-bridge"))]
        let ours: Option<Provider> = None;
        if !(own || magic || pipe || ours.is_some()) {
            return None;
        }
        let addr = windows::stereo_address(&devices::node_id(&target.id), target.pid)?;
        let provider = if own && windows::control_path(target.pid, addr, false).is_some() {
            Provider::Profile
        } else if magic && windows::control_path(target.pid, addr, true).is_some() {
            Provider::Magic
        } else if let Some(provider) = ours {
            provider
        } else if pipe {
            Provider::WPods
        } else {
            return None;
        };
        target.binding = Some((provider, addr));
        Some(target)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    Busy,
    Gone,
    Invalid,
    NoReply,
}
type Result<T> = core::result::Result<T, Failure>;

struct Shared {
    stop: Stop,
    ready: AtomicU8,
    choice: AtomicU8,
    // Interrupt a read when a choice is made, independently of the lifetime
    // of the transaction. This also works on sequential profile drivers.
    waiting: Stop,
}
impl Shared {
    fn new(ms: u64) -> Option<Self> {
        Some(Self {
            stop: Stop::new(ms)?,
            ready: AtomicU8::new(0),
            choice: AtomicU8::new(0),
            waiting: Stop::new(ms)?,
        })
    }
    fn report(&self, value: Reading) {
        self.ready.store(value.code(), Ordering::Release);
    }
    fn current(&self) -> Option<Reading> {
        if self.stop.stopped() {
            return None;
        }
        Reading::decode(self.ready.load(Ordering::Acquire))
    }
    fn ask(&self, wanted: Mode) -> bool {
        if self.current().is_none()
            || self.stop.left(3200) < 3200
            || self
                .choice
                .compare_exchange(0, wanted as u8, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
        {
            return false;
        }
        self.waiting.cancel();
        true
    }
    fn cancel(&self) {
        self.stop.cancel();
        self.waiting.cancel();
    }
    fn requested(&self) -> Option<Mode> {
        Mode::decode(self.choice.load(Ordering::Acquire))
    }
}

pub(crate) struct Job {
    pub(crate) target: Target,
    state: Arc<Shared>,
    task: Option<Task<Result<Mode>>>,
}
impl Job {
    fn spawn(
        target: Target,
        run: impl FnOnce(&Target, &Shared) -> Result<Mode> + Send + 'static,
    ) -> Option<Self> {
        let state = Arc::new(Shared::new(60_000)?);
        let copy = state.clone();
        let dev = target.clone();
        let task = Task::spawn(move || {
            let result = run(&dev, &copy);
            copy.ready.store(0, Ordering::Release);
            result
        })?;
        Some(Self {
            target,
            state,
            task: Some(task),
        })
    }
    #[cfg(all(test, feature = "airpods-bridge-lab"))]
    pub(crate) fn bench_link(target: &Target, pipe: &str, owner: u32) -> Option<Self> {
        use traypods_aap::{lab::ADDR, order::Pair};
        if !pipe.starts_with(&format!(r"\\.\pipe\TrayPods.Aap.bench.{owner}.")) {
            return None;
        }
        let pair = Pair::new(ADDR, target.pid)?;
        let io = wpods::tests::process_client(&crate::os::wide(pipe), owner)?;
        Self::spawn(target.clone(), move |_, state| {
            bridge::exchange(&io, pair, state, &|| true)
        })
    }
    pub(crate) fn open(target: &Target) -> Option<Self> {
        if cfg!(test) {
            return None;
        }
        Self::spawn(target.clone(), |dev, shared| {
            let _com = Apartment::enter().ok_or(Failure::Gone)?;
            let (provider, addr) = dev.binding.ok_or(Failure::Gone)?;
            let same = || dev.address() == Some(addr);
            if shared.stop.stopped() || !same() {
                return Err(Failure::Gone);
            }
            let mode = match provider {
                Provider::Profile | Provider::Magic => {
                    let raw = provider == Provider::Magic;
                    let path = windows::control_path(dev.pid, addr, raw).ok_or(Failure::Gone)?;
                    let io = windows::DeviceIo::open(&path).ok_or(Failure::Busy)?;
                    if raw {
                        stream::exchange(&io, stream::Framing::Direct, shared, &same)?
                    } else {
                        profile(&io, shared, &same)?
                    }
                }
                #[cfg(feature = "airpods-bridge")]
                Provider::Bridge(pid) => bridge::run(pid, addr, dev.pid, shared, &same)?,
                Provider::WPods => wpods::run(addr, shared, &same)?,
            };
            if !same() {
                return Err(Failure::Gone);
            }
            Ok(mode)
        })
    }
    pub(crate) fn current(&self) -> Option<Reading> {
        (!self.done() && self.state.stop.left(3200) >= 3200)
            .then(|| self.state.current())
            .flatten()
    }
    pub(crate) fn start(&self, d: &Device, mode: Mode) -> bool {
        self.target.matches(d) && !self.done() && self.state.ask(mode)
    }
    pub(crate) fn done(&self) -> bool {
        self.state.stop.stopped() || self.task.as_ref().is_none_or(Task::done)
    }
    pub(crate) fn finish(mut self) -> Option<Mode> {
        let wanted = self.state.requested()?;
        let actual = self.task.take()?.join(0)?.ok()?;
        (!self.state.stop.stopped() && wanted == actual).then_some(actual)
    }
    #[cfg(test)]
    pub(crate) fn simulated(target: &Target, initial: Reading, confirm: bool) -> Option<Self> {
        Self::spawn(target.clone(), move |_, shared| {
            shared.report(initial);
            shared.waiting.sleep(10_000);
            shared
                .requested()
                .filter(|_| confirm)
                .ok_or(Failure::NoReply)
        })
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.state.cancel();
    }
}

// The independent TrayPods profile prototype has a fixed four-operation ABI.
// It never accepts a Bluetooth address, PSM or a user-provided byte stream.
fn ioctl(mode: Option<Mode>) -> u32 {
    let base = (0x22 << 16) | (3 << 14) | (0x800 << 2);
    base + match mode {
        None => 0,
        Some(Mode::Cancel) => 4,
        Some(Mode::Transparent) => 8,
        Some(Mode::Off) => 12,
    }
}
fn profile_reply(bytes: &[u8], want: Option<Mode>) -> Result<Reading> {
    let [b'R', b'A', 1, v] = bytes else {
        return Err(Failure::Invalid);
    };
    let value = Reading::decode(*v).ok_or(Failure::Invalid)?;
    if want.is_some_and(|w| Reading::Known(w) != value) {
        return Err(Failure::NoReply);
    }
    Ok(value)
}
fn profile(io: &windows::DeviceIo, shared: &Shared, same: &impl Fn() -> bool) -> Result<Mode> {
    let run = |want: Option<Mode>| {
        if !same() {
            return Err(Failure::Gone);
        }
        let mut reply = [0; 4];
        let n = io
            .transfer(&shared.stop.shorter(5800), |h, ov| unsafe {
                DeviceIoControl(
                    h,
                    ioctl(want),
                    null(),
                    0,
                    reply.as_mut_ptr().cast(),
                    4,
                    core::ptr::null_mut(),
                    ov,
                )
            })
            .ok_or(Failure::NoReply)?;
        profile_reply(reply.get(..n).ok_or(Failure::Invalid)?, want)
    };
    shared.report(run(None)?);
    shared.waiting.sleep(u32::MAX);
    let wanted = shared.requested().ok_or(Failure::Gone)?;
    run(Some(wanted))?;
    Ok(wanted)
}

#[cfg(test)]
mod tests;
