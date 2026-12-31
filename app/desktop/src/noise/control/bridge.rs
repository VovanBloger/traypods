//! Optional client of our own message pipe. Only the approved pair, three
//! explicit choices and status queries are representable. No adapter access.
use super::{
    super::windows::DeviceIo,
    stream::{read, write, LIMIT},
    wpods, Failure, Mode, Reading, Result, Shared,
};
use crate::os::Stop;
use traypods_aap::{
    ipc::IpcError,
    order::{Client, Pair},
    protocol::Mode as Wire,
};

pub(super) fn run(
    owner: u32,
    addr: u64,
    pid: u16,
    shared: &Shared,
    same: &impl Fn() -> bool,
) -> Result<Mode> {
    if cfg!(test) || shared.stop.stopped() || !same() {
        return Err(Failure::Gone);
    }
    let pair = Pair::new(addr, pid).ok_or(Failure::Invalid)?;
    let io = wpods::bridge_channel(owner)?;
    exchange(&io, pair, shared, same)
}
fn failed(e: IpcError) -> Failure {
    match e {
        IpcError::Busy => Failure::Busy,
        IpcError::Timeout | IpcError::NotReady => Failure::NoReply,
        IpcError::NotConnected => Failure::Gone,
        _ => Failure::Invalid,
    }
}
fn roundtrip(
    io: &DeviceIo,
    client: &mut Client,
    stop: &Stop,
    mode: Option<Wire>,
) -> Result<Option<Reading>> {
    if stop.stopped() {
        return Err(Failure::Gone);
    }
    let frame = client.request(mode).map_err(failed)?;
    let until = stop.shorter(800);
    let mut buf = [0; LIMIT];
    write(io, &until, &frame)?;
    let reply = read(io, &until, &mut buf)?;
    Ok(client
        .reply(reply)
        .map_err(failed)?
        .and_then(|m| Reading::decode(m.wire())))
}

pub(super) fn exchange(
    io: &DeviceIo,
    pair: Pair,
    shared: &Shared,
    same: &impl Fn() -> bool,
) -> Result<Mode> {
    let mut client = Client::new(pair);
    let initial = shared.stop.shorter(6000);
    let mut current = None;
    // Only while a menu is open. Waiting is interrupted immediately by a click.
    while !shared.stop.stopped() {
        if let Some(wanted) = shared.requested() {
            if current.is_none() || !same() || shared.stop.stopped() {
                return Err(Failure::Gone);
            }
            let time = shared.stop.shorter(3000);
            if current == Some(Reading::Known(wanted)) {
                // A second read is sufficient for an unchanged mode. Never
                // issue a redundant set or a retry on a different device.
                let actual = roundtrip(io, &mut client, &time, None)?;
                return if actual == current && same() && !time.stopped() {
                    Ok(wanted)
                } else {
                    Err(Failure::Gone)
                };
            }
            let request = Wire::decode(wanted as u8).ok_or(Failure::Invalid)?;
            roundtrip(io, &mut client, &time, Some(request))?;
            while time.sleep(35) {
                roundtrip(io, &mut client, &time, None)?;
                if client.confirmed() == Some(request) {
                    return if same() && !time.stopped() {
                        Ok(wanted)
                    } else {
                        Err(Failure::Gone)
                    };
                }
            }
            return Err(Failure::NoReply);
        }
        let limit = if current.is_none() {
            &initial
        } else {
            &shared.stop
        };
        if limit.stopped() {
            return Err(Failure::NoReply);
        }
        let reported = roundtrip(io, &mut client, limit, None)?;
        // If the device button changed the selection during the click, make
        // the user open a fresh menu. Do not overwrite a newer physical choice.
        if current.is_some()
            && (reported.is_none() || (reported != current && shared.requested().is_some()))
        {
            return Err(Failure::Gone);
        }
        current = reported;
        if let Some(value) = reported {
            shared.report(value);
            shared.waiting.sleep(300);
        } else {
            shared.waiting.sleep(90);
        }
    }
    Err(Failure::Gone)
}

#[cfg(all(test, feature = "airpods-bridge-lab"))]
mod tests;
