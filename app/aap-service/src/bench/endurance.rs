use super::*;
/// Fixed-duration idle and traffic. Synthetic payloads only, no audio API.
/// Time spent in a request is distinct from the timer arriving late.
pub(super) fn measure() -> Result<()> {
    let _network = Network::start()?;
    let p = profile()?;
    let name = path()?;
    os::print("TrayPods AAP Host / isolated fixture only / endurance\n");
    let stop = Handle::event(true)?;
    let db = Fake::new();
    let mut r = Running::open(db.clone(), &p, &name, 11, &stop)?;
    let tcp = db.inner.borrow_mut().bus.tcp.take().ok_or("socket")?;
    bus::enumerate(&tcp)?;
    // A nonresponsive client must not monopolise the other menu slot.
    let stale = client::Pipe::connect(&name)?;
    client::switch(&name, Mode::Transparent, Mode::Off)?;
    let watch = |r: &mut Running<Fake>, ms| match r.watch(&stop, ms)? {
        Event::Running => Ok(()),
        _ => Err("endurance lease lost"),
    };
    let idle = metrics::Pace::start()?;
    let before = metrics::sample(&r.worker.process)?;
    before.print("idle_start");
    let mut wakes = 0;
    while idle.elapsed()? < 10_000_000 {
        watch(&mut r, 500)?;
        wakes += 1;
    }
    let at_idle = metrics::sample(&r.worker.process)?;
    at_idle.print("idle_end");
    os::print(&format!(
        "idle_us={} combined_cpu_us={} host_waits={wakes}\n",
        idle.elapsed()?,
        at_idle.cpu_us(&before)
    ));
    if stale.read() != Err("menu disconnected") {
        return Err("slow menu did not expire");
    }
    drop(stale);
    client::switch(&name, Mode::Off, Mode::Cancel)?;
    watch(&mut r, 0)?;
    bus::voice(&tcp, true)?;
    let base = metrics::sample(&r.worker.process)?;
    const N: usize = 30000;
    let mut peak = base.private();
    let mut min = peak;
    let mut high = base.handles();
    let mut worst = 0;
    let mut slow = 0;
    let mut late = 0;
    let mut hist = [0u32; 121];
    let timer = metrics::Pace::start()?;
    for i in 0..N {
        let at = (i as u64) * 3000;
        timer.until(at)?;
        let start = timer.elapsed()?;
        bus::paced(&tcp, i)?;
        let span = timer.elapsed()?.saturating_sub(start);
        worst = worst.max(span);
        hist[(span / 25).min(120) as usize] += 1;
        if span >= 3000 {
            slow += 1
        }
        if start.saturating_sub(at) >= 3000 {
            late += 1
        }
        if i % 50 == 0 {
            watch(&mut r, 0)?;
        }
        if i % 250 == 0 {
            let m = metrics::sample(&r.worker.process)?;
            peak = peak.max(m.private());
            min = min.min(m.private());
            high = high.max(m.handles());
        }
    }
    let runtime = timer.elapsed()?;
    let after = metrics::sample(&r.worker.process)?;
    after.print("paced_end");
    let mut total = 0;
    let bin = hist
        .iter()
        .position(|&n| {
            total += n;
            total as usize >= N * 99 / 100
        })
        .unwrap_or(120);
    let upper = if bin == 120 {
        worst + 1
    } else {
        (bin as u64 + 1) * 25
    };
    os::print(&format!("paced_ticks={N} verified_replies={} voice_bytes_each={} wall_us={runtime} combined_cpu_us={} late_timer_3ms={late} batch_over_3ms={slow} p99_batch_below_us={upper} max_batch_us={worst}\n",N*14,N*51,after.cpu_us(&base)));
    os::print(&format!("private_low={min} private_high={peak} sample_count={} handles_start={} handles_high={high} handles_end={}\n",N/250+1,base.handles(),after.handles()));
    if after.handles() > base.handles() + 2 {
        return Err("handle growth during traffic");
    }
    bus::voice(&tcp, false)?;
    client::switch(&name, Mode::Cancel, Mode::Transparent)?;
    r.close()?;
    db.verify()?;
    drop((r, tcp));
    let mut baseline = 0;
    let mut last = 0;
    let mut top = 0;
    for i in 0..=32 {
        let db = Fake::new();
        {
            let mut host = Running::open(db.clone(), &p, &name, 0, &stop)?;
            let sock = db.inner.borrow_mut().bus.tcp.take().ok_or("cycle socket")?;
            bus::enumerate(&sock)?;
            if i % 4 == 0 {
                client::switch(&name, Mode::Transparent, Mode::Cancel)?;
            }
            host.close()?;
        }
        db.verify()?;
        last = metrics::handles()?;
        if i == 0 {
            baseline = last
        }
        top = top.max(last);
    }
    os::print(&format!("additional_cycles=32 handles_after_warmup={baseline} handles_high={top} handles_final={last}\n"));
    if last > baseline + 1 {
        return Err("handle leak after cycles");
    }
    os::print("PASS synthetic=true idle=true paced=true recovery=true\n");
    Ok(())
}
