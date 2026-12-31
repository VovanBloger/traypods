//! Only the fixture's own parent and pump handles. Windows private commit
//! is additive. Working sets can share DLL pages, so do not add them.
use crate::{
    os::{self, ok, Handle},
    Result,
};
use core::ptr::null;
use windows_sys::Win32::{
    Foundation::*,
    System::{Performance::*, ProcessStatus::*, Threading::*},
};

pub struct Usage {
    private: usize,
    working: usize,
    handles: u32,
    cpu: u64,
}
impl Usage {
    fn get(h: HANDLE) -> Result<Self> {
        let mut m = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        let mut handles = 0;
        let mut f = [FILETIME::default(); 4];
        let [start, end, kernel, user] = &mut f;
        ok(
            unsafe { K32GetProcessMemoryInfo(h, (&raw mut m).cast(), m.cb) },
            "own memory",
        )?;
        ok(
            unsafe { GetProcessHandleCount(h, &mut handles) },
            "own handles",
        )?;
        ok(
            unsafe { GetProcessTimes(h, start, end, kernel, user) },
            "own CPU",
        )?;
        let ticks = |f: &FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        Ok(Self {
            private: m.PrivateUsage,
            working: m.WorkingSetSize,
            handles,
            cpu: ticks(kernel) + ticks(user),
        })
    }
}
pub struct Pair(Usage, Usage);
pub fn sample(process: &Handle) -> Result<Pair> {
    Ok(Pair(
        Usage::get(unsafe { GetCurrentProcess() })?,
        Usage::get(process.0)?,
    ))
}
impl Pair {
    pub fn print(&self, phase: &str) {
        let (host, pump) = (&self.0, &self.1);
        os::print(&format!("sample={phase} private_host={} private_pump={} private_combined={} ws_host={} ws_pump={} handles_host={} handles_pump={}\n",
            host.private,pump.private,self.private(),host.working,pump.working,host.handles,pump.handles));
    }
    pub fn private(&self) -> usize {
        self.0.private + self.1.private
    }
    pub fn handles(&self) -> u32 {
        self.0.handles + self.1.handles
    }
    pub fn cpu_us(&self, baseline: &Self) -> u64 {
        (self.0.cpu + self.1.cpu).saturating_sub(baseline.0.cpu + baseline.1.cpu) / 10
    }
}
pub fn handles() -> Result<u32> {
    Ok(Usage::get(unsafe { GetCurrentProcess() })?.handles)
}
pub struct Pace {
    timer: Handle,
    hz: i64,
    base: i64,
}
impl Pace {
    fn counter() -> Result<i64> {
        let mut t = 0;
        ok(unsafe { QueryPerformanceCounter(&mut t) }, "clock")?;
        Ok(t)
    }
    pub fn start() -> Result<Self> {
        let timer = Handle::take(unsafe {
            CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        })?;
        let mut hz = 0;
        ok(unsafe { QueryPerformanceFrequency(&mut hz) }, "frequency")?;
        if hz <= 0 {
            return Err("timer frequency");
        }
        Ok(Self {
            timer,
            hz,
            base: Self::counter()?,
        })
    }
    pub fn elapsed(&self) -> Result<u64> {
        let now = Self::counter()?.saturating_sub(self.base);
        Ok((i128::from(now) * 1_000_000 / i128::from(self.hz)) as u64)
    }
    pub fn until(&self, at: u64) -> Result<()> {
        let left = at.saturating_sub(self.elapsed()?);
        if left == 0 {
            return Ok(());
        }
        let due = -10 * (left.min(1_000_000) as i64);
        // Relative, one-shot, no wake, no global timer-resolution change.
        ok(
            unsafe { SetWaitableTimer(self.timer.0, &due, 0, None, null(), 0) },
            "timer",
        )?;
        if os::wait(&[self.timer.0], 2000)?.is_none() {
            return Err("timer stalled");
        }
        Ok(())
    }
}

/// This counter lives only in the instrumented synthetic pump. It measures
/// processing after recv through sending the replies. No sleep or network
/// transit to the calling process is charged to this window.
pub struct Work {
    hz: i64,
    slow: u32,
    max: u64,
    count: u32,
    hist: [u32; 301],
}
impl Work {
    pub fn new(sample: bool) -> Result<Self> {
        let mut hz = 0;
        if sample {
            ok(
                unsafe { QueryPerformanceFrequency(&mut hz) },
                "worker clock",
            )?;
            if hz <= 0 {
                return Err("worker clock rate");
            }
        }
        Ok(Self {
            hz,
            slow: 0,
            max: 0,
            count: 0,
            hist: [0; 301],
        })
    }
    pub fn start(&self) -> Result<i64> {
        if self.hz == 0 {
            Ok(0)
        } else {
            Pace::counter()
        }
    }
    pub fn elapsed(&mut self, t: i64) -> Result<()> {
        if self.hz == 0 {
            return Ok(());
        }
        let n = Pace::counter()?.saturating_sub(t);
        let dt = (i128::from(n) * 1_000_000 / i128::from(self.hz)) as u64;
        self.count += 1;
        self.hist[(dt / 10).min(300) as usize] += 1;
        self.max = self.max.max(dt);
        if dt >= 3000 {
            self.slow += 1;
        }
        Ok(())
    }
    pub fn finish(&self) {
        if self.count == 0 {
            return;
        }
        let mut total = 0;
        let p99 = self
            .hist
            .iter()
            .position(|&n| {
                total += n;
                u64::from(total) * 100 >= u64::from(self.count) * 99
            })
            .unwrap_or(300);
        let hi = if p99 == 300 {
            self.max + 1
        } else {
            (p99 as u64 + 1) * 10
        };
        os::print(&format!(
            "worker_windows={} p99_window_below_us={} max_window_us={} windows_over_3ms={}\n",
            self.count, hi, self.max, self.slow
        ));
    }
}
