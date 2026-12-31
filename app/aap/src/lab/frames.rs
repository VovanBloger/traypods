use super::*;

pub(super) fn field(buf: &[u8], pos: usize) -> u32 {
    u32::from_be_bytes(buf[pos..pos + 4].try_into().unwrap())
}

fn header(seq: u32, ep: u32, inbound: bool, len: u32, n: u32) -> Vec<u8> {
    let mut v = Vec::with_capacity(48 + len as usize);
    for value in [
        1,
        seq,
        65537,
        u32::from(inbound),
        ep,
        if n == 0 { 0 } else { 2 },
        len,
        0,
        if n == 0 { u32::MAX } else { n },
        u32::from(n != 0),
        0,
        0,
    ] {
        v.extend(value.to_be_bytes());
    }
    v
}
pub fn read(seq: u32, ep: u32) -> Vec<u8> {
    header(seq, ep, true, if ep == 1 { 260 } else { 1028 }, 0)
}
pub fn alt(seq: u32, n: u8) -> Vec<u8> {
    let mut p = header(seq, 0, false, 0, 0);
    p[40..48].copy_from_slice(&[1, 11, n, 0, 1, 0, 0, 0]);
    p
}
pub(super) fn voice(seq: u32, inbound: bool, frame: usize) -> Vec<u8> {
    let mut p = header(seq, 3, inbound, 51, 3);
    if !inbound {
        p.extend((0..51).map(|i| pattern(frame * 51 + i, 0x51)));
    }
    for n in 0..3u32 {
        for f in [n * 17, 17, 0, 0] {
            p.extend(f.to_be_bytes());
        }
    }
    p
}
pub(super) fn payload(h: u16, frame: usize) -> Vec<u8> {
    let mut data = [0; 192];
    for (i, b) in data.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(13).wrapping_add(h as u8);
    }
    data[..8].copy_from_slice(&(frame as u64).to_le_bytes());
    acl(h, 0x44, &data)
}
pub(super) fn packet(seq: u32, h: u16, frame: usize) -> Vec<u8> {
    let b = payload(h, frame);
    let mut tx = header(seq, 2, false, b.len() as u32, 0);
    tx.extend(b);
    tx
}
#[cfg(test)]
pub(super) fn unlink(seq: u32, target: u32) -> Vec<u8> {
    let mut x = header(seq, 0, false, 0, 0);
    x[..4].copy_from_slice(&2u32.to_be_bytes());
    x[20..].fill(0);
    x[20..24].copy_from_slice(&target.to_be_bytes());
    x
}
pub(super) fn valid(b: &[u8]) -> bool {
    b.len() >= 48
        && field(b, 0) == 3
        && b[8..24] == [0; 16]
        && field(b, 36) == 0
        && b[40..48] == [0; 8]
}
pub fn batch(frame: usize, call: bool) -> Vec<u8> {
    // A USB/IP read may contain many requests. Interleave the event channel,
    // both voice endpoints and all four simulated media links.
    let start = (frame as u32).wrapping_mul(32).wrapping_add(1000);
    let mut reqs = Vec::with_capacity(1750);
    if call {
        reqs.extend(voice(start, true, frame));
        reqs.extend(voice(start + 1, false, frame));
    }
    for k in 0..4 {
        reqs.extend(read(start + 2 + k, 1));
        reqs.extend(read(start + 6 + k, 2));
        reqs.extend(packet(start + 10 + k, MAX + k as u16, frame));
    }
    reqs
}
pub(super) fn step(s: &mut Session<Radio>, now: u64, frame: usize, call: bool) -> Result<usize> {
    let reqs = batch(frame, call);
    let v = s.step(&reqs, now)?;
    verify(&v, frame, call)
}
pub fn verify(v: &[Vec<u8>], frame: usize, call: bool) -> Result<usize> {
    let start = (frame as u32).wrapping_mul(32).wrapping_add(1000);
    if v.len() != 12 + 2 * usize::from(call) {
        return Err("missing or extra response");
    }
    let mut seen = 0u16;
    for b in v {
        if !valid(b) {
            return Err("invalid completion");
        }
        let k = field(b, 4).wrapping_sub(start);
        if k > 13 || seen & (1 << k) != 0 {
            return Err("duplicate sequence");
        }
        seen |= 1 << k;
        let ok = match k {
            0 | 1 if call => {
                let d = if k == 0 { 99 } else { 48 };
                b.len() == d + 48
                    && field(b, 24) == 51
                    && field(b, 32) == 3
                    && (0..3)
                        .all(|n| field(b, d + n * 16 + 8) == 17 && field(b, d + n * 16 + 12) == 0)
                    && (k == 1 || (0..51).all(|i| b[48 + i] == pattern(frame * 51 + i, 0xd3)))
            }
            2..=5 => {
                b.get(48..) == Some(&[19, 5, 1, MAX as u8 + (k - 2) as u8, 0, 1, 0])
                    && field(b, 24) == 7
            }
            6..=9 => {
                b.get(48..) == Some(payload(MAX + (k - 6) as u16, frame).as_slice())
                    && field(b, 24) == 200
            }
            10..=13 => b.len() == 48 && field(b, 24) == 200,
            _ => false,
        };
        if !ok {
            return Err("echo bytes or credits changed");
        }
    }
    Ok(v.len())
}
