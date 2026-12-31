//! The only remote inputs are three canonical version fields, a byte count
//! and a digest. The publisher signs those exact bytes (including LF).
//! Neither filenames, URLs nor commands can be supplied by a release.
use alloc::string::String;
use core::ptr::{null, null_mut};
use windows_sys::Win32::Security::Cryptography::*;

pub(super) const MAX_FEED: usize = 384;
const MAX_SIZE: usize = 8 * 1024 * 1024;
pub(crate) const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Version([u16; 3]);

fn decimal(field: &str) -> Option<usize> {
    if field.is_empty()
        || (field.len() > 1 && field.starts_with('0'))
        || !field.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    field.parse().ok()
}

impl Version {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        let mut parts = s.split('.');
        let mut out = [0; 3];
        for slot in &mut out {
            *slot = decimal(parts.next()?)?.try_into().ok()?;
        }
        parts.next().is_none().then_some(Self(out))
    }
    pub(crate) fn label(self) -> String {
        let [a, b, c] = self.0;
        format!("{a}.{b}.{c}")
    }
}

pub(crate) fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    fn nibble(c: u8) -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            _ => None,
        }
    }
    if s.len() != 2 * N {
        return None;
    }
    let mut bytes = [0; N];
    for (b, pair) in bytes.iter_mut().zip(s.as_bytes().chunks_exact(2)) {
        *b = (nibble(pair[0])? << 4) | nibble(pair[1])?;
    }
    Some(bytes)
}

pub(crate) fn hash(bytes: &[u8]) -> Option<[u8; 32]> {
    let mut digest = [0; 32];
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            bytes.as_ptr(),
            bytes.len().try_into().ok()?,
            digest.as_mut_ptr(),
            32,
        )
    };
    (status >= 0).then_some(digest)
}

fn authentic(bytes: &[u8], signature: &[u8; 64], public: &[u8; 72]) -> bool {
    let Some(digest) = hash(bytes) else {
        return false;
    };
    unsafe {
        let mut key = null_mut();
        if BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            null_mut(),
            BCRYPT_ECCPUBLIC_BLOB,
            &mut key,
            public.as_ptr(),
            72,
            0,
        ) < 0
        {
            return false;
        }
        let valid =
            BCryptVerifySignature(key, null(), digest.as_ptr(), 32, signature.as_ptr(), 64, 0) >= 0;
        BCryptDestroyKey(key);
        valid
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) struct Release {
    pub version: Version,
    pub len: usize,
    digest: [u8; 32],
}

impl Release {
    #[cfg(test)]
    pub(super) fn sample(version: Version) -> Self {
        Self {
            version,
            len: 16_384,
            digest: [0; 32],
        }
    }
    pub fn read(feed: &[u8]) -> Option<Self> {
        Self::verify(feed, include_str!("public-key.txt").trim())
    }
    fn verify(feed: &[u8], key: &str) -> Option<Self> {
        if feed.len() > MAX_FEED {
            return None;
        }
        let text = core::str::from_utf8(feed).ok()?.strip_suffix('\n')?;
        let (body, sig) = text.rsplit_once('\n')?;
        let mut fields = body.split('\n');
        if fields.next()? != "TrayPods/1 Windows-x64" {
            return None;
        }
        let version = Version::parse(fields.next()?)?;
        let len = decimal(fields.next()?)?;
        if !(16_384..=MAX_SIZE).contains(&len) {
            return None;
        }
        let digest = unhex(fields.next()?)?;
        if fields.next().is_some()
            || !authentic(&feed[..body.len() + 1], &unhex(sig)?, &unhex(key)?)
        {
            return None;
        }
        Some(Self {
            version,
            len,
            digest,
        })
    }
    pub fn newer(&self) -> bool {
        Version::parse(CURRENT).is_some_and(|current| self.version > current)
    }
    pub fn matches(&self, exe: &[u8]) -> bool {
        exe.len() == self.len && exe.starts_with(b"MZ") && hash(exe) == Some(self.digest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_versions_without_aliases() {
        let v = |n: &str| Version::parse(n).unwrap();
        assert!(v("0.1.9") < v("0.1.10"));
        assert!(v("0.1.10") < v("0.2.0"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert_eq!(v(CURRENT).label(), CURRENT);
        for s in [
            "",
            "1",
            "1.2",
            ".1.2",
            "+1.2.3",
            "01.2.3",
            "1.2.3.",
            "1.2.3\n",
            "1.2.3.4",
            "v1.2.3",
            "1.2.3-beta",
            "65536.0.0",
            "1.2.3/evil",
        ] {
            assert!(Version::parse(s).is_none(), "{s}");
        }
    }
    // A throwaway test key signs a synthetic 16 KiB file. Production accepts
    // only public-key.txt, never this fixture.
    const TEST_KEY:&str="4543533120000000a98758376d87ca0519899685fb36b658e921a72e781fa9c5a73f80fc66cff162bc2628c3001a451aaaf166ac0a5a580fc668fcd1da8b96966d9d78966eb29b70";
    const FEED:&[u8]=b"TrayPods/1 Windows-x64\n0.1.11\n16384\n5b4f1e3c6bc336b41e6e96bbf63252fd67c675f290eace00ca4bd6044172d53d\n5e2c7e84ff8cbf870b8bc89018da504e197dd338e6ca86fdac599efa0262a5b5b03c2aa906127625ee3a2de2030499a313d8b2349c0ab2de683cb3485792fb9b\n";
    #[test]
    fn signed_metadata_is_bound_to_the_complete_executable() {
        let r = Release::verify(FEED, TEST_KEY).unwrap();
        assert!(Release::read(FEED).is_none());
        assert_eq!(r.version.label(), "0.1.11");
        let mut exe = vec![0; 16_384];
        exe[..2].copy_from_slice(b"MZ");
        assert!(r.matches(&exe));
        assert!(!r.matches(&exe[1..]));
        exe[100] ^= 1;
        assert!(!r.matches(&exe));
        exe[100] ^= 1;
        exe.push(0);
        assert!(!r.matches(&exe));
        assert!(!Release {
            version: Version::parse(CURRENT).unwrap(),
            ..r
        }
        .newer());
        assert!(!Release {
            version: Version::parse("0.0.0").unwrap(),
            ..r
        }
        .newer());
        assert!(Release {
            version: Version::parse("65535.0.0").unwrap(),
            ..r
        }
        .newer());
    }
    #[test]
    fn reject_changed_unsigned_oversized_or_truncated_metadata() {
        for n in 0..FEED.len() {
            assert!(Release::verify(&FEED[..n], TEST_KEY).is_none());
            let mut data = FEED.to_vec();
            data[n] ^= 1;
            assert!(Release::verify(&data, TEST_KEY).is_none());
        }
        for suffix in [&b"\n"[..], b"extra\n", b"\0", b"\r\n"] {
            assert!(Release::verify(&[FEED, suffix].concat(), TEST_KEY).is_none());
        }
        assert!(Release::verify(&[b'x'; MAX_FEED + 1], TEST_KEY).is_none());
        assert!(Release::verify(FEED, "bad key").is_none());
        assert!(unhex::<2>("fF00").is_none());
        assert_eq!(unhex::<2>("ff10"), Some([255, 16]));
    }
}
