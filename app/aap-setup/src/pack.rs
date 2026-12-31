//! Flat, compile-time menu of six vendor files and one service.
//! No path names, lengths, commands or offsets are read from input at runtime.
use crate::digest::{sha, Digest};
use alloc::vec::Vec;
use windows_sys::Win32::Storage::Compression::*;

pub struct Part {
    pub name: &'static str,
    pub start: usize,
    pub end: usize,
    pub hash: Digest,
}
include!(concat!(env!("OUT_DIR"), "/parts.rs"));
pub static PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bundle.bin"));
pub const HOST: usize = 6;
pub struct Package(Vec<u8>);
impl Package {
    pub fn decode(blob: &[u8]) -> Option<Self> {
        if sha(blob)? != SEAL || LEN > 800_000 {
            return None;
        }
        let mut bytes = vec![0; LEN];
        let mut size = 0;
        let mut handle = core::ptr::null_mut();
        let valid = unsafe {
            if CreateDecompressor(COMPRESS_ALGORITHM_LZMS, core::ptr::null(), &mut handle) == 0 {
                return None;
            }
            let done = Decompress(
                handle,
                blob.as_ptr().cast(),
                blob.len(),
                bytes.as_mut_ptr().cast(),
                LEN,
                &mut size,
            );
            CloseDecompressor(handle);
            done != 0
        };
        if !valid || size != LEN {
            return None;
        }
        Self::checked(bytes)
    }
    fn checked(raw: Vec<u8>) -> Option<Self> {
        let mut end = 0;
        for file in &PARTS {
            if end != file.start
                || file.start >= file.end
                || sha(raw.get(file.start..file.end)?)? != file.hash
            {
                return None;
            }
            end = file.end;
        }
        (raw.len() == end).then_some(Self(raw))
    }
    pub fn at(&self, id: usize) -> &[u8] {
        &self.0[PARTS[id].start..PARTS[id].end]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn size_order_and_names_are_fixed() {
        assert_eq!(
            PARTS.map(|p| p.name),
            [
                "usbip2_filter.cat",
                "usbip2_filter.inf",
                "usbip2_filter.sys",
                "usbip2_ude.cat",
                "usbip2_ude.inf",
                "usbip2_ude.sys",
                "TrayPods-Aap-Host.exe"
            ]
        );
        let bundle = Package::decode(PACKED).unwrap();
        assert_eq!(bundle.at(HOST).starts_with(b"MZ"), cfg!(feature = "bundle"));
        if cfg!(feature = "bundle") {
            assert_eq!(PARTS[HOST].start, 246972)
        }
    }
    #[test]
    fn corrupt_compressed_bytes_never_reach_decoder() {
        for i in [0, PACKED.len() / 2, PACKED.len() - 1] {
            let mut copy = PACKED.to_vec();
            copy[i] ^= 1;
            assert!(Package::decode(&copy).is_none());
        }
        for n in [0, PACKED.len() / 2, PACKED.len() - 1] {
            assert!(Package::decode(&PACKED[..n]).is_none());
        }
    }
    #[test]
    fn recheck_each_exact_original_after_decompression() {
        let source = Package::decode(PACKED).unwrap();
        for part in PARTS {
            let mut d = source.0.clone();
            d[part.end - 1] ^= 1;
            assert!(Package::checked(d).is_none());
        }
        let mut trailing = source.0;
        trailing.push(0);
        assert!(Package::checked(trailing).is_none());
    }
}
