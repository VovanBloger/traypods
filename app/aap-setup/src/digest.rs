use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
pub type Digest = [u8; 32];
pub fn sha(data: &[u8]) -> Option<Digest> {
    let mut value = [0; 32];
    let len = u32::try_from(data.len()).ok()?;
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            core::ptr::null(),
            0,
            data.as_ptr(),
            len,
            value.as_mut_ptr(),
            32,
        )
    };
    (status >= 0).then_some(value)
}
