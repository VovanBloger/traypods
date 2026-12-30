//! Windows' lossless LZMS format. Files are pinned before decompression.
//! Only the exporter ever creates a compressor. There is no resident DLL
//! handle and a missing API leaves the normal offline fallback in place.
use alloc::vec::Vec;
use core::ffi::c_void;
use windows_sys::{core::BOOL, Win32::Storage::Compression::*};

crate::system_api::bindings! {
    "cabinet.dll";
    open: CreateDecompressor(u32,*const COMPRESS_ALLOCATION_ROUTINES,*mut DECOMPRESSOR_HANDLE)-> BOOL,
    unpack: Decompress(DECOMPRESSOR_HANDLE,*const c_void,usize,*mut c_void,usize,*mut usize)-> BOOL,
    close: CloseDecompressor(DECOMPRESSOR_HANDLE)-> BOOL,
}

const MAGIC: &[u8; 4] = b"TPZ\x01";
pub(crate) fn decode(data: &[u8]) -> Option<Vec<u8>> {
    let (head, data) = data.split_at_checked(6)?;
    let n = u16::from_le_bytes([head[4], head[5]]) as usize;
    if &head[..4] != MAGIC || n == 0 || data.is_empty() || data.len() > super::MAX_SIZE - 6 {
        return None;
    }
    let api = Api::load()?;
    let mut dst = vec![0u8; n];
    let mut handle = core::ptr::null_mut();
    let mut written = 0;
    unsafe {
        if (api.open)(COMPRESS_ALGORITHM_LZMS, core::ptr::null(), &mut handle) == 0 {
            return None;
        }
        let ok = (api.unpack)(
            handle,
            data.as_ptr().cast(),
            data.len(),
            dst.as_mut_ptr().cast(),
            n,
            &mut written,
        );
        (api.close)(handle);
        (ok != 0 && written == n).then_some(dst)
    }
}

#[cfg(test)]
pub(crate) fn encode(data: &[u8]) -> Vec<u8> {
    assert!((1..=u16::MAX as usize).contains(&data.len()));
    let mut dst = vec![0u8; super::MAX_SIZE];
    dst[..4].copy_from_slice(MAGIC);
    dst[4..6].copy_from_slice(&(data.len() as u16).to_le_bytes());
    let mut written = 0;
    let mut handle = core::ptr::null_mut();
    unsafe {
        assert_ne!(
            CreateCompressor(COMPRESS_ALGORITHM_LZMS, core::ptr::null(), &mut handle),
            0
        );
        let ok = Compress(
            handle,
            data.as_ptr().cast(),
            data.len(),
            dst[6..].as_mut_ptr().cast(),
            dst.len() - 6,
            &mut written,
        );
        CloseCompressor(handle);
        assert_ne!(ok, 0);
    }
    dst.truncate(written + 6);
    dst
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compressed_bytes_round_trip_with_bounded_output() {
        for n in [511, 8192, 65535] {
            let original: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
            let packed = encode(&original);
            assert!(packed.len() < n);
            assert_eq!(decode(&packed), Some(original));
        }
    }
    #[test]
    fn wrong_length_truncation_and_unknown_version_are_rejected() {
        let packed = encode(&[0x20; 2048]);
        for len in [0, 1, 5, 6, 7, packed.len() / 2] {
            assert!(decode(&packed[..len]).is_none());
        }
        for (at, value) in [(3, 2), (5, 0), (5, 7), (5, 9)] {
            let mut bad = packed.clone();
            bad[at] = value;
            assert!(decode(&bad).is_none())
        }
        assert!(decode(&vec![0u8; super::super::MAX_SIZE + 1]).is_none());
    }
}
