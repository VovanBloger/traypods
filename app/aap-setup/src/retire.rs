//! Only compare to the canonical Windows path learned from the verified package.
//! Do not expand caller-controlled environment variables, links or '..'.
use crate::{
    digest::{sha, Digest},
    engine::{Fault, Res},
};
use alloc::string::String;
use core::num::NonZeroU128;

pub fn path(root: &str, raw: &str) -> Res<String> {
    let system = r"\SystemRoot\";
    let path = if raw
        .get(..system.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(system))
    {
        format!(r"{}\{}", root, &raw[system.len()..])
    } else {
        String::from(raw)
    };
    let prefix = format!(r"{}\System32\DriverStore\FileRepository\", root);
    let rest = path.get(prefix.len()..).ok_or(Fault::UnknownOwner)?;
    if !path[..prefix.len()].eq_ignore_ascii_case(&prefix)
        || rest.split('\\').count() != 2
        || rest
            .split('\\')
            .any(|p| p.is_empty() || p.ends_with(['.', ' ']))
        || rest.contains(['/', ':', '"', '\0'])
    {
        return Err(Fault::UnknownOwner);
    }
    Ok(path.to_ascii_lowercase())
}

pub fn proof(id: NonZeroU128, name: &str, image: &str, display: &str) -> Res<Digest> {
    sha(format!("TP-DRIVER-1\0{id}\0{name}\0{image}\0{display}").as_bytes()).ok_or(Fault::Trust)
}
pub fn authorize(
    expected: Digest,
    actual: Digest,
    disabled: bool,
    stopped: bool,
    orphan: bool,
    independent: bool,
) -> Res<()> {
    if expected == [0; 32] || actual != expected {
        return Err(Fault::UnknownOwner);
    }
    if !disabled || !stopped || !orphan || !independent {
        return Err(Fault::ReturnPending);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn store_location_is_learned_per_windows_installation() {
        for root in [r"C:\Windows", r"D:\Windows Lab", r"E:\WinNT"] {
            for suffix in ["7b9fe3782d94f4f7", "a244db900de91201"] {
                let rel = format!(
                    r"System32\DriverStore\FileRepository\usbip2_ude.inf_amd64_{suffix}\usbip2_ude.sys"
                );
                let relative = format!(r"\SystemRoot\{rel}");
                let full = format!(r"{root}\{rel}");
                assert_eq!(path(root, &relative), Ok(full.to_ascii_lowercase()));
                assert_eq!(
                    path(root, &full.to_ascii_uppercase()),
                    path(root, &relative)
                );
            }
        }
    }
    #[test]
    fn ambiguous_paths_are_not_owners() {
        for value in [
            r"C:\temp\x.sys",
            r"C:\WindowsX\System32\DriverStore\FileRepository\a\x.sys",
            r"\SystemRoot\System32\DriverStore\FileRepository\..\x.sys",
            r"\SystemRoot\System32\DriverStore\FileRepository\foo\x.sys:stream",
            r"\\host\store\x.sys",
            r"\SystemRoot\System32\DriverStore\FileRepository\a\b\x.sys",
            "",
        ] {
            assert!(path(r"C:\Windows", value).is_err());
        }
    }
    #[test]
    fn every_ownership_and_liveness_condition_is_required() {
        let id = NonZeroU128::new(19).unwrap();
        let h = proof(id, "controller", "path1", "driver").unwrap();
        for foreign in [
            [0; 32],
            proof(id, "controller", "path2", "driver").unwrap(),
            proof(id, "filter", "path1", "driver").unwrap(),
            proof(id, "controller", "path1", "changed").unwrap(),
            proof(
                NonZeroU128::new(20).unwrap(),
                "controller",
                "path1",
                "driver",
            )
            .unwrap(),
        ] {
            assert_eq!(
                authorize(foreign, h, true, true, true, true),
                Err(Fault::UnknownOwner)
            );
        }
        for mask in 0..16 {
            assert_eq!(
                authorize(
                    h,
                    h,
                    mask & 1 != 0,
                    mask & 2 != 0,
                    mask & 4 != 0,
                    mask & 8 != 0
                )
                .is_ok(),
                mask == 15
            );
        }
    }
}
