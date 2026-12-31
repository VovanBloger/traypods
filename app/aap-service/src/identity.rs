//! Pure checks shared by the native backend and the isolated test fixtures.
use crate::{
    contract::{Driver, Target},
    recovery::DriverState,
    Result,
};

pub fn version(value: &str) -> Result<u64> {
    let mut parts = value.split('.');
    let mut packed = 0u64;
    for _ in 0..4 {
        let word = parts.next().ok_or("short package version")?;
        if word.is_empty() || word.len() > 5 || !word.bytes().all(|v| v.is_ascii_digit()) {
            return Err("non-numeric package version");
        }
        packed = (packed << 16)
            | u64::from(
                word.parse::<u16>()
                    .map_err(|_| "package version overflow")?,
            );
    }
    if parts.next().is_some() || packed == 0 {
        return Err("package version");
    }
    Ok(packed)
}

/// SetupGetInfPublishedNameW can return only a filename. Never infer
/// ownership by stripping arbitrary parent directories from an absolute path.
pub fn published_match(
    name: &str,
    base: &str,
    system: &str,
    input: &str,
    store: &str,
    expected_store: &str,
) -> bool {
    (name.eq_ignore_ascii_case(base) || name.eq_ignore_ascii_case(system))
        && (input.eq_ignore_ascii_case(system) || input.eq_ignore_ascii_case(store))
        && store.eq_ignore_ascii_case(expected_store)
}

pub fn same_package(actual: &Driver, expected: &Driver) -> bool {
    actual.inf.eq_ignore_ascii_case(&expected.inf)
        && actual.section.eq_ignore_ascii_case(&expected.section)
        && actual.service.eq_ignore_ascii_case(&expected.service)
        && actual.version == expected.version
}

pub const BLUETOOTH: u128 = 0xe0cbf06c_cd8b_4647_bb8a_263b43f0f974;
pub const USB_DEVICE: u128 = 0x88bae032_5a81_49f0_bc3d_a4ff138216d6;
pub fn same_node(t: &Target, instance: &str, parent: &str, container: u128) -> bool {
    instance.eq_ignore_ascii_case(&t.instance)
        && parent.eq_ignore_ascii_case(&t.parent)
        && container == t.container
}
pub struct Snapshot<'a> {
    pub instance: &'a str,
    pub parent: &'a str,
    pub container: u128,
    pub driver: Option<&'a Driver>,
    pub class: u128,
    pub started: bool,
    pub unconfigured: bool,
}
impl Snapshot<'_> {
    pub fn classify(&self, t: &Target) -> DriverState {
        if !same_node(t, self.instance, self.parent, self.container) {
            return DriverState::Foreign;
        }
        use DriverState::*;
        let original = self.driver.is_some_and(|d| same_package(d, &t.original));
        let bridge = self.driver.is_some_and(|d| same_package(d, &t.bridge));
        if original && self.class == BLUETOOTH {
            return if self.started {
                Original
            } else if t.inbox() && self.unconfigured {
                BluetoothClassOnly
            } else {
                Transition
            };
        }
        if bridge && (!t.inbox() || self.class == USB_DEVICE) {
            return if self.started { Bridge } else { StoppedBridge };
        }
        // Only recover with durable, matching intent. A missing *set* of
        // properties is distinct from a failed read or a mixed package.
        if t.inbox() {
            if self.class == USB_DEVICE && (original || self.driver.is_none()) {
                return UsbClassOnly;
            }
            if self.class == BLUETOOTH && (bridge || self.driver.is_none()) {
                return BluetoothClassOnly;
            }
        }
        Foreign
    }
}

/// SetupAPI gives a variable length hardware ID followed by optional
/// compatible IDs. Only the first (hardware) ID of a driver model is used.
/// It must match a whole ID from the bus, never a prefix or a display name.
pub fn model_id(fields: &[u16], offset: u32, compat_len: u32) -> Option<&[u16]> {
    let n = offset as usize;
    if !(2..=201).contains(&n)
        || n > fields.len()
        || compat_len as usize > fields.len() - n
        || fields[n - 1] != 0
        || fields[..n - 1].contains(&0)
    {
        return None;
    }
    Some(&fields[..n - 1])
}
pub fn bus_id(model: &[u16], ids: &[u16]) -> bool {
    !model.is_empty()
        && ids.ends_with(&[0, 0])
        && ids
            .split(|&v| v == 0)
            .take_while(|v| !v.is_empty())
            .any(|v| matches_interface(model, v))
}
/// Require exactly one target. Never choose a driver or interface by order.
pub fn unique_path(paths: &[u16]) -> Result<&[u16]> {
    let n = paths
        .iter()
        .position(|&u| u == 0)
        .ok_or("interface string")?;
    if n < 5
        || paths.len() < n + 2
        || paths[n..].iter().any(|&v| v != 0)
        || paths.get(..4) != Some(&[92, 92, 63, 92])
    {
        return Err("missing or ambiguous interface");
    }
    Ok(&paths[..=n])
}

pub fn matches_interface(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(&a, &b)| {
            a == b || (a < 128 && b < 128 && (a as u8).eq_ignore_ascii_case(&(b as u8)))
        })
}

pub fn pair_owner(row: [u32; 5], source: u16, listener: u16) -> bool {
    let addr = u32::from_ne_bytes([127, 0, 0, 1]);
    source != 0
        && listener != 0
        && source != listener
        && row
            == [
                addr,
                u32::from(source.to_be()),
                addr,
                u32::from(listener.to_be()),
                4,
            ]
}

/// A matching VID/PID alone can never certify a virtual Bluetooth adapter.
/// The caller additionally proves ancestry under the chosen virtual hub.
pub fn virtual_match(
    t: &Target,
    port: u32,
    instance: &str,
    locations: &[u16],
    bluetooth_class: bool,
    service: &str,
    started: bool,
) -> bool {
    if !started
        || !bluetooth_class
        || !(1..=256).contains(&port)
        || instance.eq_ignore_ascii_case(&t.instance)
        || !instance
            .get(..4)
            .is_some_and(|s| s.eq_ignore_ascii_case("USB\\"))
        || !instance
            .split('\\')
            .nth(1)
            .is_some_and(|s| s.eq_ignore_ascii_case(t.instance.split('\\').nth(1).unwrap_or("")))
        || !service.eq_ignore_ascii_case(&t.original.service)
        || !locations.ends_with(&[0, 0])
    {
        return false;
    }
    let part = alloc::format!("#USB({port})")
        .encode_utf16()
        .collect::<alloc::vec::Vec<_>>();
    locations
        .split(|v| *v == 0)
        .any(|l| l.len() > part.len() && matches_interface(&l[l.len() - part.len()..], &part))
}
