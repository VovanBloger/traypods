//! Single data owner. The heartbeat runs on the very same thread that
//! services USB and the local menu; a hung transfer cannot fake progress.
use crate::{
    menu::Pipe,
    net::{Network, Socket},
    os::{self, Handle},
    process::Launch,
    Result,
};
use alloc::vec::Vec;
use traypods_aap::{
    proxy::UsbHciTransport,
    session::{Session, State},
};

pub fn child() -> Result<()> {
    let launch = Launch::receive()?;
    let _network = Network::start()?;
    let (listener, port) = Socket::listen()?;
    let ticket = launch.gate(port)?;
    #[cfg(feature = "bench")]
    let radio = {
        if launch.case == 3 {
            return Ok(());
        }
        let mut r = traypods_aap::lab::Radio::new();
        r.prepare();
        r
    };
    #[cfg(feature = "windows-service")]
    let radio = crate::system::open_radio(&launch.profile.target)?;
    let descriptor = radio.descriptor();
    if descriptor.id_vendor != launch.profile.target.vid
        || descriptor.id_product != launch.profile.target.pid
    {
        return Err("radio descriptor mismatch");
    }
    launch.ready.signal()?;
    let (peer, first) = listener.admit(&ticket, &launch.stop)?;
    let mut session = Session::for_import(radio, os::tick(), &ticket.bus)?;
    let mut data = vec![0u8; 16 * 1024];
    let mut pipes = launch
        .pipes
        .into_iter()
        .map(Pipe::new)
        .collect::<Result<Vec<_>>>()?;
    let approved = launch.profile.allowed()?;
    let network = Handle::event(true)?;
    peer.arm(network.0)?;
    let initial = session.step(&first, os::tick())?;
    if session.state() != State::Attached || initial.len() != 1 || initial[0].len() != 320 {
        return Err("import rejected");
    }
    peer.batch(&initial)?;
    launch.online.signal()?;
    #[cfg(feature = "bench")]
    match launch.case {
        1 => unsafe { windows_sys::Win32::System::Threading::ExitProcess(81) },
        2 => unsafe { windows_sys::Win32::System::Threading::Sleep(30000) },
        _ => {}
    }
    #[cfg(feature = "bench")]
    let mut work = crate::bench::metrics::Work::new(launch.case == 11)?;
    let mut pulse = 0;
    let mut events = Vec::with_capacity(32);
    loop {
        if launch.stop.signaled()? {
            break;
        }
        let now = os::tick();
        if now >= pulse {
            launch.beat.signal()?;
            pulse = now + 600;
        }
        // Bound work per turn. Even a flooded USB peer gets no more than
        // four windows before checking stop, timeouts and menu operations.
        let mut progressed = false;
        for _ in 0..4 {
            let Some(n) = peer.recv(&mut data)? else {
                break;
            };
            #[cfg(feature = "bench")]
            let start = work.start()?;
            session.drain_input(&data[..n], os::tick, |responses| peer.batch(responses))?;
            #[cfg(feature = "bench")]
            work.elapsed(start)?;
            progressed = true;
        }
        if !progressed {
            session.drain_input(&[], os::tick, |responses| peer.batch(responses))?;
        }
        for p in &mut pipes {
            p.service(&mut session, &launch.profile.sid, &approved)?;
        }
        let Some(core) = session.attached() else {
            return Err("session lost");
        };
        let room = core.interest();
        events.clear();
        events.extend([launch.stop.0, network.0]);
        events.extend(pipes.iter().map(|pipe| pipe.event.0));
        #[cfg(feature = "windows-service")]
        let ready = {
            events.extend(core.transport.wait_events(room));
            core.transport.ready(room)
        };
        #[cfg(feature = "bench")]
        let ready = (room.event && !core.transport.events.is_empty())
            || (room.acl && !core.transport.inbound.is_empty())
            || !core.transport.voice.is_empty();
        let deadline = pipes
            .iter()
            .map(Pipe::deadline)
            .chain(session.deadline())
            .fold(pulse, u64::min);
        let timeout = if ready {
            0
        } else {
            deadline.saturating_sub(os::tick()).min(600) as u32
        };
        match os::wait(&events, timeout)? {
            Some(0) => break,
            Some(1) => peer.acknowledge(network.0)?,
            _ => {}
        }
    }
    #[cfg(feature = "bench")]
    work.finish();
    session.close()
}
