//! Local bindings for a paired Mini and an optional fallback receiver.
#[path = "endpoints.rs"]
mod endpoints;
use crate::com::{invoke, Object, Raw};
use crate::os::text;
use alloc::string::String;
use core::ptr::null_mut;
pub(crate) use endpoints::*;
use windows_sys::Win32::System::Registry::*;

pub(crate) use crate::profile::{mini_id, vault_id};
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Devices {
    pub connected: bool,
    pub phones: bool,
    pub mini_selected: bool,
    pub phones_selected: bool,
}

pub fn paired() -> bool {
    property(
        mini_id(),
        "{b3f8fa53-0004-438e-9003-51a46e139bfc},2",
        RRF_RT_REG_SZ,
    )
    .is_some_and(|v| stereo(&text(&v)))
}
fn is_vault(id: &str) -> bool {
    let Some(form) = property(
        id,
        "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},0",
        RRF_RT_REG_DWORD,
    ) else {
        return false;
    };
    form == [3, 0]
        && property(
            id,
            "{b3f8fa53-0004-438e-9003-51a46e139bfc},6",
            RRF_RT_REG_SZ,
        )
        .is_some_and(|v| same(&text(&v), "Vault White"))
}
pub fn connected() -> bool {
    System.active(mini_id()) && paired()
}
pub fn vault() -> Option<String> {
    crate::profile::owner()?.headset.as_ref()?;
    if System.active(vault_id()) {
        return Some(vault_id().into());
    }
    let e = Object::enumerator()?;
    let mut ptr = null_mut();
    unsafe {
        let hr = invoke!(e,3,u32=>0,u32=>1,*mut Raw=>&mut ptr);
        let list = Object::owned(hr, ptr)?;
        let mut count = 0;
        if invoke!(list,3,*mut u32=>&mut count) < 0 {
            return None;
        }
        let mut found = None;
        for i in 0..count {
            let mut p = null_mut();
            let hr = invoke!(list,4,u32=>i,*mut Raw=>&mut p);
            let id = Object::owned(hr, p)?.name(5)?;
            if is_vault(&id) {
                if found.is_some() {
                    return None;
                }
                found = Some(id)
            }
        }
        found
    }
}
pub fn snapshot() -> Devices {
    let selected = current();
    let phones = vault();
    let connected = connected();
    Devices {
        connected,
        phones: phones.is_some(),
        mini_selected: connected && selected.as_ref().is_some_and(|x| same(x, mini_id())),
        phones_selected: phones
            .as_ref()
            .zip(selected.as_ref())
            .is_some_and(|(a, b)| same(a, b)),
    }
}
// Same single KSPROPERTY_ONESHOT_RECONNECT request as the working client.
// Reserved for an explicit click with no reachable home control channel.
pub fn local_reconnect(inspect_only: bool) -> bool {
    reconnect_output(mini_id(), inspect_only)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn read_only_windows() {
        let _apartment = Apartment::enter().unwrap();
        let devices = snapshot();
        println!(
            "read only: {devices:?}, paired={}, driver={}, roles={}",
            paired(),
            local_reconnect(true),
            System.defaults().is_some()
        );
        assert!(paired());
        assert!(System.defaults().is_some());
    }
}
