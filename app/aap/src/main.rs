//! Local synthetic USB/IP session. No adapter, networking, audio or installer.
#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]

extern crate alloc;
#[cfg(not(test))]
mod runtime;
use alloc::format;
use core::ptr::{null, null_mut};
use traypods_aap::lab::call;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
    Storage::FileSystem::WriteFile,
    System::{
        Console::{GetStdHandle, STD_OUTPUT_HANDLE},
        Performance::*,
        Threading::*,
    },
};

fn write(s: &str) -> bool {
    let out = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    let mut bytes = s.as_bytes();
    while !bytes.is_empty() {
        let mut n = 0;
        if unsafe { WriteFile(out, bytes.as_ptr(), bytes.len() as u32, &mut n, null_mut()) } == 0
            || n == 0
        {
            return false;
        }
        bytes = &bytes[n as usize..];
    }
    true
}

fn ticks() -> i64 {
    let mut t = 0;
    unsafe { QueryPerformanceCounter(&mut t) };
    t
}
struct Timer(HANDLE);
impl Drop for Timer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}
impl Timer {
    fn make() -> Option<Self> {
        for flags in [CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, 0] {
            let h = unsafe { CreateWaitableTimerExW(null(), null(), flags, TIMER_ALL_ACCESS) };
            if !h.is_null() {
                return Some(Self(h));
            }
        }
        None
    }
    fn until(&self, target: i64, hz: i64) -> traypods_aap::Result<()> {
        let delta = target - ticks();
        if delta <= 0 {
            return Ok(());
        }
        let due = -(delta * 10_000_000 / hz).max(1);
        if unsafe { SetWaitableTimer(self.0, &due, 0, None, null(), 0) } == 0
            || unsafe { WaitForSingleObject(self.0, 2500) } != WAIT_OBJECT_0
        {
            return Err("local timer");
        }
        Ok(())
    }
}
fn cpu_us() -> Option<u64> {
    use windows_sys::Win32::Foundation::FILETIME;
    let mut f = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut f;
    if unsafe { GetProcessTimes(GetCurrentProcess(), a, b, c, d) } == 0 {
        return None;
    }
    let n = |t: &FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Some((n(c) + n(d)) / 10)
}
#[derive(Default)]
struct Work {
    bins: [u32; 24],
    worst: i64,
    over: u32,
}
impl Work {
    fn add(&mut self, us: i64) {
        let upper = (us.max(1) as u64).next_power_of_two().trailing_zeros() as usize;
        self.bins[upper.min(23)] += 1;
        self.worst = self.worst.max(us);
        if us > 3000 {
            self.over += 1;
        }
    }
    fn p99(&self) -> i64 {
        let total = self.bins.iter().sum::<u32>();
        if total == 0 {
            return 0;
        }
        let mut seen = 0;
        for (i, n) in self.bins.iter().enumerate() {
            seen += *n;
            if seen * 100 >= total * 99 {
                return if i == 23 { self.worst } else { 1 << i };
            }
        }
        self.worst
    }
}
fn run(arg: Option<&[u8]>) -> i32 {
    let (frames,cycles,clocked)=match arg{
        None|Some(b"--help")=>return i32::from(!write("TrayPods AAP Lab | synthetic only\n--self-test   quick protocol check\n--soak        10 minutes of simulated traffic, accelerated\n--day         24 simulated hours with 98 mode confirmations\n--paced       30 seconds with a local 3 ms timer\n--idle        30 seconds of event-driven standby\n")),
        Some(b"--self-test")=>(64,8,false),
        Some(b"--soak")=>(200_000,1000,false),
        Some(b"--day")=>(28_800_000,10_000,false),
        Some(b"--paced")=>(10_000,0,true),
        Some(b"--idle")=>(0,0,true),
        _=>return 2,
    };
    let mut hz = 0;
    if unsafe { QueryPerformanceFrequency(&mut hz) } == 0 || hz <= 0 {
        return 3;
    }
    let timer = if clocked {
        match Timer::make() {
            None => return 3,
            t => t,
        }
    } else {
        None
    };
    let mut late = 0;
    let mut max_late = 0;
    #[cfg(not(test))]
    let before = runtime::usage().0;
    let start = ticks();
    let cpu_start = cpu_us();
    if frames == 0 {
        let Some(clock) = timer else { return 3 };
        if let Err(why) = call::idle(30, |i| clock.until(start + hz * i64::from(i), hz)) {
            write(&format!("FAIL {why}\n"));
            return 1;
        }
        #[cfg(not(test))]
        let (residual, peak) = {
            let (end, peak) = runtime::usage();
            (end.saturating_sub(before), peak)
        };
        #[cfg(test)]
        let (residual, peak) = (0, 0);
        let cpu = cpu_us()
            .zip(cpu_start)
            .map(|(a, b)| a.saturating_sub(b))
            .unwrap_or(u64::MAX);
        let elapsed = (ticks() - start) * 1_000_000 / hz;
        let ok=write(&format!("TrayPods-AAP-Lab synthetic=true idle=true\nheartbeat_checks=30 idle_radio_submits=0 restorations=1 elapsed_us={elapsed} process_cpu_us={cpu} rust_heap_peak_bytes={peak} retained_rust_bytes={residual}\n"));
        return i32::from(!ok || residual != 0 || cpu == u64::MAX);
    }
    let mut work = Work::default();
    let mut began = 0i64;
    let run = call::measured(frames, cycles, |frame, end| {
        if end {
            if clocked {
                work.add(((ticks() - began) * 1_000_000 + hz - 1) / hz);
            }
            return Ok(());
        }
        if let Some(ref timer) = timer {
            let target = start + hz * (frame as i64 * 3) / 1000;
            timer.until(target, hz)?;
            began = ticks();
            let lag = (began - target).max(0) * 1_000_000 / hz;
            if lag > 3000 {
                late += 1;
            }
            max_late = max_late.max(lag);
        }
        Ok(())
    });
    let elapsed = (ticks() - start) * 1_000_000 / hz;
    #[cfg(not(test))]
    let (residual, peak) = {
        let (end, peak) = runtime::usage();
        (end.saturating_sub(before), peak)
    };
    #[cfg(test)]
    let (residual, peak) = (0, 0);
    let cpu = cpu_us()
        .zip(cpu_start)
        .map(|(a, b)| a.saturating_sub(b))
        .unwrap_or(u64::MAX);
    match run {
        Err(e) => {
            write(&format!("FAIL {e}\n"));
            1
        }
        Ok(s) => {
            let ok=write(&format!("TrayPods-AAP-Lab synthetic=true\nframes={} simulated_ms={} media_echoes={} usb_audio_and_media_replies={} voice_tx_bytes={} voice_rx_bytes={} mode_confirmations={}\nadditional_cycles={} restorations={} elapsed_us={} late_over_3ms={} worst_timer_lag_us={} rust_heap_peak_bytes={} retained_rust_bytes={} process_cpu_us={cpu} timed_work={} work_p99_upper_us={} worst_work_us={} work_over_3ms={}\n",
                s.frames,s.frames*3,s.frames*4,s.replies,s.sent,s.received,s.confirmations,s.cycles,s.recoveries,elapsed,late,max_late,peak,residual,clocked,work.p99(),work.worst,work.over));
            i32::from(!ok || residual != 0 || cpu == u64::MAX)
        }
    }
}
#[cfg(test)]
#[test]
fn no_hardware_or_network_cli() {
    for arg in [b"--serve".as_slice(), b"--install", b"--probe", b"--status"] {
        assert_eq!(run(Some(arg)), 2);
    }
}
