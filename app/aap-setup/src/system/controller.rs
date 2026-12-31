//! One exact root devnode with an installer-generated, persisted ID.
//! No broad UpdateDriverForPlugAndPlayDevices call or port-based removal.
use super::{packages, text, wide};
use crate::{
    engine::{Fault, Res},
    receipt::Receipt,
};
use alloc::{string::String, vec::Vec};
use core::ptr::null_mut;
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, Properties::*},
    Foundation::*,
    System::{SystemInformation::GetTickCount64, Threading::Sleep},
};
const HW: &str = r"ROOT\USBIP_WIN2\UDE";
fn usb_class(g: windows_sys::core::GUID) -> bool {
    let c = GUID_DEVCLASS_USB;
    (g.data1, g.data2, g.data3, g.data4) == (c.data1, c.data2, c.data3, c.data4)
}
fn instance(r: &Receipt) -> String {
    format!(r"ROOT\TRAYPODS_AAP_{:032X}\0000", r.id.get())
}
struct Node {
    h: HDEVINFO,
    info: SP_DEVINFO_DATA,
}
impl Drop for Node {
    fn drop(&mut self) {
        unsafe {
            SetupDiDestroyDeviceInfoList(self.h);
        }
    }
}
impl Node {
    fn empty() -> Res<Self> {
        let h = unsafe { SetupDiCreateDeviceInfoList(core::ptr::null(), null_mut()) };
        if h == 0 || h == -1 {
            return Err(Fault::Device);
        }
        Ok(Self {
            h,
            info: SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            },
        })
    }
    fn open(name: &str) -> Res<Option<Self>> {
        let mut d = Self::empty()?;
        if unsafe { SetupDiOpenDeviceInfoW(d.h, wide(name).as_ptr(), null_mut(), 0, &mut d.info) }
            == 0
        {
            return if unsafe { GetLastError() } == ERROR_NO_SUCH_DEVINST {
                Ok(None)
            } else {
                Err(Fault::Device)
            };
        }
        if !node_name(d.info.DevInst)?.eq_ignore_ascii_case(name) {
            return Err(Fault::Conflict);
        }
        Ok(Some(d))
    }
    fn property(&self, key: &DEVPROPKEY, kind: u32) -> Res<Option<Vec<u16>>> {
        let mut words = vec![0u16; 4096];
        let mut ty = 0;
        let mut n = 0;
        if unsafe {
            SetupDiGetDevicePropertyW(
                self.h,
                &self.info,
                key,
                &mut ty,
                words.as_mut_ptr().cast(),
                (words.len() * 2) as u32,
                &mut n,
                0,
            )
        } == 0
        {
            return if unsafe { GetLastError() } == ERROR_NOT_FOUND {
                Ok(None)
            } else {
                Err(Fault::Device)
            };
        }
        if ty != kind || n < 2 || !n.is_multiple_of(2) || n as usize > words.len() * 2 {
            return Err(Fault::Conflict);
        }
        words.truncate(n as usize / 2);
        if words.last() != Some(&0) {
            return Err(Fault::Conflict);
        }
        Ok(Some(words))
    }
    fn single(&self, key: &DEVPROPKEY) -> Res<Option<String>> {
        self.property(key, DEVPROP_TYPE_STRING)?
            .map(|s| {
                if s[..s.len() - 1].contains(&0) {
                    return Err(Fault::Conflict);
                }
                text(&s)
            })
            .transpose()
    }
    fn identity(&self, r: &Receipt, partial: bool) -> Res<()> {
        let hardware = self
            .property(&DEVPKEY_Device_HardwareIds, DEVPROP_TYPE_STRING_LIST)?
            .ok_or(Fault::Conflict)?;
        if hardware != wide(concat!("ROOT\\USBIP_WIN2\\UDE", "\0"))
            || !usb_class(self.info.ClassGuid)
        {
            return Err(Fault::Conflict);
        }
        let name = packages::oem(r.published[1].ok_or(Fault::UnknownOwner)?);
        for (key, expected) in [
            (&DEVPKEY_Device_DriverInfPath, name.as_str()),
            (&DEVPKEY_Device_Service, "usbip2_ude"),
            (&DEVPKEY_Device_DriverInfSection, "ude_Device"),
        ] {
            match self.single(key)? {
                Some(x) if super::common::controller_property(&x, expected) => (),
                None if partial => (),
                _ => return Err(Fault::Conflict),
            }
        }
        Ok(())
    }
    fn ready(&self) -> Res<()> {
        let (mut status, mut problem) = (0, 0);
        if unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, self.info.DevInst, 0) }
            != CR_SUCCESS
        {
            return Err(Fault::Device);
        }
        if status & DN_NEED_RESTART != 0 {
            return Err(Fault::Reboot);
        }
        if status & (DN_STARTED | DN_HAS_PROBLEM | DN_WILL_BE_REMOVED | DN_DEVICE_DISCONNECTED)
            != DN_STARTED
            || problem != 0
        {
            return Err(Fault::Device);
        }
        Ok(())
    }
    fn quiet(&self, inf: Option<&str>) -> Res<()> {
        let mut p = SP_DEVINSTALL_PARAMS_W {
            cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32,
            ..Default::default()
        };
        if unsafe { SetupDiGetDeviceInstallParamsW(self.h, &self.info, &mut p) } == 0 {
            return Err(Fault::Device);
        }
        p.Flags |= DI_QUIETINSTALL;
        p.FlagsEx |= DI_FLAGSEX_NOUIONQUERYREMOVE;
        if let Some(inf) = inf {
            let path = wide(inf);
            if path.len() > p.DriverPath.len() {
                return Err(Fault::Files);
            }
            p.Flags |= DI_ENUMSINGLEINF;
            p.DriverPath.fill(0);
            p.DriverPath[..path.len()].copy_from_slice(&path);
        }
        if unsafe { SetupDiSetDeviceInstallParamsW(self.h, &self.info, &p) } == 0 {
            return Err(Fault::Device);
        }
        Ok(())
    }
    fn bind(&mut self, path: &str, old: bool) -> Res<()> {
        self.quiet(Some(path))?;
        let t = SPDIT_COMPATDRIVER;
        if unsafe { SetupDiBuildDriverInfoList(self.h, &mut self.info, t) } == 0 {
            return Err(Fault::Driver);
        }
        let mut entry = SP_DRVINFO_DATA_V2_W {
            cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32,
            ..Default::default()
        };
        let mut other = entry;
        if unsafe { SetupDiEnumDriverInfoW(self.h, &self.info, t, 0, &mut entry) } == 0
            || unsafe { SetupDiEnumDriverInfoW(self.h, &self.info, t, 1, &mut other) } != 0
            || unsafe { GetLastError() } != ERROR_NO_MORE_ITEMS
            || entry.DriverVersion
                != if old {
                    0x0012_0019_0023_03d8
                } else {
                    0x000c_0001_001e_0193
                }
        {
            return Err(Fault::Driver);
        }
        let mut details = SP_DRVINSTALL_PARAMS {
            cbSize: size_of::<SP_DRVINSTALL_PARAMS>() as u32,
            ..Default::default()
        };
        if unsafe { SetupDiGetDriverInstallParamsW(self.h, &self.info, &entry, &mut details) } == 0
            || details.Flags & DNF_INF_IS_SIGNED == 0
            || details.Flags
                & (DNF_BAD_DRIVER | DNF_NODRIVER | DNF_INET_DRIVER | DNF_OLD_INET_DRIVER)
                != 0
        {
            return Err(Fault::Trust);
        }
        let mut reboot = 0;
        let ok = unsafe { DiInstallDevice(null_mut(), self.h, &self.info, &entry, 0, &mut reboot) };
        if reboot != 0 {
            return Err(Fault::Reboot);
        }
        if ok == 0 {
            return Err(Fault::Driver);
        }
        Ok(())
    }
}
fn node_name(id: u32) -> Res<String> {
    let mut name = [0u16; 201];
    if unsafe { CM_Get_Device_IDW(id, name.as_mut_ptr(), 201, 0) } != CR_SUCCESS {
        return Err(Fault::Device);
    }
    text(&name)
}
fn children(parent: u32) -> Res<Vec<u32>> {
    let mut out = Vec::new();
    let mut id = 0;
    let mut rc = unsafe { CM_Get_Child(&mut id, parent, 0) };
    while rc == CR_SUCCESS {
        if out.contains(&id) || out.len() >= 64 {
            return Err(Fault::Device);
        }
        out.push(id);
        let prev = id;
        rc = unsafe { CM_Get_Sibling(&mut id, prev, 0) };
    }
    if rc != CR_NO_SUCH_DEVNODE {
        return Err(Fault::Device);
    }
    Ok(out)
}
fn root_hub(id: u32) -> Res<Node> {
    let name = node_name(id)?;
    if !name.to_ascii_uppercase().starts_with("USB\\ROOT_HUB30\\") {
        return Err(Fault::Conflict);
    }
    let d = Node::open(&name)?.ok_or(Fault::Device)?;
    if d.info.DevInst != id {
        return Err(Fault::Conflict);
    }
    Ok(d)
}
pub fn ready(r: &Receipt) -> Res<()> {
    let node = match r.shared {
        Some(x) => external(x, false)?,
        None => Node::open(&instance(r))?.ok_or(Fault::Device)?,
    };
    node.identity(r, false)?;
    node.ready()?;
    let hubs = children(node.info.DevInst)?;
    if hubs.is_empty() {
        return Err(Fault::Device);
    }
    for id in hubs {
        let hub = root_hub(id)?;
        hub.ready()?;
        let stack = hub
            .property(&DEVPKEY_Device_Stack, DEVPROP_TYPE_STRING_LIST)?
            .ok_or(Fault::Device)?;
        if !stack.split(|v| *v == 0).any(|s| {
            String::from_utf16(s).is_ok_and(|x| x.eq_ignore_ascii_case(r"\Driver\usbip2_filter"))
        }) {
            return Err(Fault::Device);
        }
    }
    Ok(())
}
pub fn create(r: &Receipt) -> Res<()> {
    let path = packages::check(r)?;
    let mut node = Node::empty()?;
    let name = instance(r);
    if Node::open(&name)?.is_some() {
        return Err(Fault::Conflict);
    }
    if unsafe {
        SetupDiCreateDeviceInfoW(
            node.h,
            wide(&name).as_ptr(),
            &GUID_DEVCLASS_USB,
            core::ptr::null(),
            null_mut(),
            0,
            &mut node.info,
        )
    } == 0
    {
        return Err(Fault::Device);
    }
    let mut hw = wide(HW);
    hw.push(0);
    if unsafe {
        SetupDiSetDeviceRegistryPropertyW(
            node.h,
            &mut node.info,
            SPDRP_HARDWAREID,
            hw.as_ptr().cast(),
            (hw.len() * 2) as u32,
        )
    } == 0
    {
        return Err(Fault::Device);
    }
    node.quiet(None)?;
    if unsafe { SetupDiCallClassInstaller(DIF_REGISTERDEVICE, node.h, &node.info) } == 0 {
        return Err(Fault::Device);
    }
    if !node_name(node.info.DevInst)?.eq_ignore_ascii_case(&name) {
        return Err(Fault::Conflict);
    }
    node.bind(&path, false)?;
    drop(node);
    let start = unsafe { GetTickCount64() };
    loop {
        match ready(r) {
            Ok(()) => return Ok(()),
            Err(Fault::Reboot) => return Err(Fault::Reboot),
            Err(e) if unsafe { GetTickCount64() }.saturating_sub(start) > 12000 => return Err(e),
            _ => unsafe { Sleep(150) },
        }
    }
}
pub fn remove(r: &Receipt) -> Res<()> {
    let name = instance(r);
    let Some(node) = Node::open(&name)? else {
        return Ok(());
    };
    packages::check(r)?;
    node.identity(r, true)?;
    // A different user may have connected a device through this host since
    // setup. Refuse to remove it or its children in that case.
    for hub in children(node.info.DevInst)? {
        let _ = root_hub(hub)?;
        if !children(hub)?.is_empty() {
            return Err(Fault::Busy);
        }
    }
    node.quiet(None)?;
    let mut reboot = 0;
    let ok = unsafe { DiUninstallDevice(null_mut(), node.h, &node.info, 0, &mut reboot) };
    drop(node);
    if reboot != 0 {
        return Err(Fault::Reboot);
    }
    if ok == 0 || Node::open(&name)?.is_some() {
        return Err(Fault::Busy);
    }
    Ok(())
}

use super::scm;
use crate::{digest::sha, receipt::Shared};
fn single_root() -> Res<String> {
    let mut names = [0u16; 2048];
    let key = wide("usbip2_ude");
    if unsafe {
        CM_Get_Device_ID_ListW(
            key.as_ptr(),
            names.as_mut_ptr(),
            names.len() as u32,
            CM_GETIDLIST_FILTER_SERVICE | CM_GETIDLIST_DONOTGENERATE,
        )
    } != CR_SUCCESS
    {
        return Err(Fault::ExternalUsbip);
    }
    let mut list = names.split(|&v| v == 0).filter(|s| !s.is_empty());
    let name = String::from_utf16(list.next().ok_or(Fault::ExternalUsbip)?)
        .map_err(|_| Fault::Conflict)?;
    if list.next().is_some()
        || !name.to_ascii_uppercase().starts_with("ROOT\\")
        || name.to_ascii_uppercase().starts_with("ROOT\\TRAYPODS_AAP_")
    {
        return Err(Fault::ExternalUsbip);
    }
    Ok(name)
}
fn external(x: Shared, idle: bool) -> Res<Node> {
    let name = single_root()?;
    if sha(name.as_bytes()) != Some(x.node) {
        return Err(Fault::Conflict);
    }
    let n = Node::open(&name)?.ok_or(Fault::Device)?;
    n.ready()?;
    if idle {
        let hubs = children(n.info.DevInst)?;
        if hubs.is_empty() {
            return Err(Fault::Device);
        }
        for hub in hubs {
            root_hub(hub)?.ready()?;
            if !children(hub)?.is_empty() {
                return Err(Fault::Busy);
            }
        }
    }
    Ok(n)
}
fn original(x: Shared) -> Res<String> {
    let mut r = Receipt::begin(core::num::NonZeroU128::MIN, [1; 32]);
    r.shared = Some(x);
    r.published = x.original.map(Some);
    ready(&r)?;
    let mut path = String::new();
    for i in 0..2 {
        let (inf, image) =
            packages::verified(i, x.original[i], x.upgrade)?.ok_or(Fault::ExternalUsbip)?;
        scm::validate_image(i, &image)?;
        path = inf;
    }
    Ok(path)
}
pub(super) fn detect() -> Res<Option<Shared>> {
    if scm::tray_present()? {
        return Err(Fault::ExistingInstall);
    }
    if !scm::shared_pair()? {
        packages::vacant()?;
        if packages::find(0, true)?.is_some() || packages::find(1, true)?.is_some() {
            return Err(Fault::ExternalUsbip);
        }
        return Ok(None);
    }
    let current = [packages::find(0, false)?, packages::find(1, false)?];
    let (upgrade, original) = match current {
        [Some(a), Some(b)] => (false, [a, b]),
        [None, None] => (
            true,
            [
                packages::find(0, true)?.ok_or(Fault::ExternalUsbip)?,
                packages::find(1, true)?.ok_or(Fault::ExternalUsbip)?,
            ],
        ),
        _ => return Err(Fault::ExternalUsbip),
    };
    let x = Shared {
        upgrade,
        original,
        node: sha(single_root()?.as_bytes()).ok_or(Fault::Trust)?,
    };
    external(x, true)?;
    original_check(x)?;
    Ok(Some(x))
}
pub(super) fn accept_root(r: &Receipt) -> Res<()> {
    packages::check(r)?;
    if let Some(x) = r.shared {
        if !x.upgrade {
            return Err(Fault::Conflict);
        }
        external(x, true)?;
        for (i, n) in x.original.into_iter().enumerate() {
            packages::verified(i, n, true)?.ok_or(Fault::UnknownOwner)?;
        }
    }
    ready(r)?;
    for i in 0..2 {
        scm::capture(r, i)?;
    }
    Ok(())
}
pub(super) fn original_check(x: Shared) -> Res<()> {
    original(x).map(|_| ())
}
pub(super) fn attach(r: &Receipt, x: Shared) -> Res<()> {
    let target = packages::check(r)?;
    original(x)?;
    let mut node = external(x, true)?;
    if x.upgrade {
        node.bind(&target, false)?;
        drop(node);
        wait_for(|| external(x, true)?.identity(r, false))?;
        // An existing hub may keep its previous extension after the UDE changes.
        // Refresh only this empty virtual hub, never a class of matching USB hubs.
        if scm::capture(r, 0).is_err() {
            // Refresh only when we can prove it still uses the old package.
            let old = packages::verified(0, x.original[0], true)?.ok_or(Fault::UnknownOwner)?;
            scm::validate_image(0, &old.1)?;
            refresh_hub(x)?;
        }
        wait_for(|| {
            ready(r)?;
            for i in 0..2 {
                scm::capture(r, i)?;
            }
            Ok(())
        })?;
    }
    ready(r)
}
fn wait_for(mut f: impl FnMut() -> Res<()>) -> Res<()> {
    let start = unsafe { GetTickCount64() };
    loop {
        match f() {
            Ok(()) => return Ok(()),
            Err(Fault::Reboot) => return Err(Fault::Reboot),
            Err(e) if unsafe { GetTickCount64() }.saturating_sub(start) > 9000 => return Err(e),
            _ => unsafe { Sleep(150) },
        }
    }
}
fn refresh_hub(x: Shared) -> Res<()> {
    let dev = external(x, true)?;
    let hubs = children(dev.info.DevInst)?;
    let [id] = hubs.as_slice() else {
        return Err(Fault::Conflict);
    };
    let hub = root_hub(*id)?;
    if !hub
        .single(&DEVPKEY_Device_Service)?
        .is_some_and(|s| s.eq_ignore_ascii_case("USBHUB3"))
        || !hub
            .single(&DEVPKEY_Device_DriverInfPath)?
            .is_some_and(|s| s.eq_ignore_ascii_case("usbhub3.inf"))
        || !children(*id)?.is_empty()
    {
        return Err(Fault::Conflict);
    }
    hub.quiet(None)?;
    let mut reboot = 0;
    let ok = unsafe {
        DiInstallDevice(
            null_mut(),
            hub.h,
            &hub.info,
            core::ptr::null(),
            0,
            &mut reboot,
        )
    };
    if reboot != 0 {
        return Err(Fault::Reboot);
    }
    if ok == 0 {
        return Err(Fault::Driver);
    }
    Ok(())
}
pub(super) fn restore(r: &Receipt, x: Shared) -> Res<()> {
    if !x.upgrade || original(x).is_ok() {
        return Ok(());
    }
    let mut node = external(x, true)?;
    let old = packages::verified(1, x.original[1], true)?
        .ok_or(Fault::UnknownOwner)?
        .0;
    packages::verified(0, x.original[0], true)?.ok_or(Fault::UnknownOwner)?;
    let mut prior = *r;
    prior.published = x.original.map(Some);
    if node.identity(&prior, false).is_err() {
        node.identity(r, false)?;
        // A successful earlier attach pins both kernel service configurations.
        // Never undo somebody else's later replacement.
        for i in 0..2 {
            if r.bindings[i] != [0; 32] && scm::capture(r, i)? != r.bindings[i] {
                return Err(Fault::UnknownOwner);
            }
        }
        packages::verified(1, r.published[1].ok_or(Fault::UnknownOwner)?, false)?
            .ok_or(Fault::UnknownOwner)?;
        node.bind(&old, true)?;
    }
    drop(node);
    wait_for(|| external(x, true)?.identity(&prior, false))?;
    packages::restore_filter(r)?;
    wait_for(|| original_check(x))
}
