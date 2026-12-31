//! Exact-instance PnP binding. Only approved, published packages already in
//! the Driver Store are candidates. There is no path for staging an INF, no
//! hardware-ID-wide update, installer shell, disable, reboot or null driver.
use crate::{
    contract::{Driver, Target},
    identity::{self, Snapshot, BLUETOOTH, USB_DEVICE},
    os::{self, ok, Handle},
    recovery::DriverState,
    switch::{self, Choice},
    Result,
};
use alloc::{string::String, vec::Vec};
use core::{
    mem::ManuallyDrop,
    ptr::{null, null_mut},
};
use traypods_aap::winusb::WinUsbRadio;
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, Properties::*},
        Foundation::*,
        Storage::FileSystem::*,
        System::Threading::Sleep,
    },
};
#[cfg(feature = "setup-inventory")]
#[allow(dead_code)] // the installer library is the only consumer
pub(crate) mod inventory;
mod package;

const USB: u128 = 0x36fc9e60_c465_11cf_8056_444553540000;
const VHCI: u128 = 0xb4030c06_dc5f_4fcc_87eb_e5515a0935c0;
fn guid(g: GUID) -> u128 {
    (u128::from(g.data1) << 96)
        | (u128::from(g.data2) << 80)
        | (u128::from(g.data3) << 64)
        | u128::from(u64::from_be_bytes(g.data4))
}
fn string(buf: &[u16]) -> Result<String> {
    let n = buf
        .iter()
        .position(|&ch| ch == 0)
        .ok_or("missing string terminator")?;
    if n == 0 {
        return Err("empty string");
    }
    String::from_utf16(&buf[..n]).map_err(|_| "invalid UTF16 property")
}
fn node_id(dev: u32) -> Result<String> {
    let mut buf = [0u16; 201];
    if unsafe { CM_Get_Device_IDW(dev, buf.as_mut_ptr(), buf.len() as u32, 0) } != CR_SUCCESS {
        return Err("node missing");
    }
    string(&buf)
}

enum Source<'a> {
    Compatible,
    Global(&'a str),
    Inherited(&'a str),
}
struct Node {
    set: HDEVINFO,
    info: SP_DEVINFO_DATA,
}
impl Drop for Node {
    fn drop(&mut self) {
        unsafe {
            SetupDiDestroyDeviceInfoList(self.set);
        }
    }
}
impl Node {
    fn empty() -> Result<Self> {
        let set = unsafe { SetupDiCreateDeviceInfoList(null(), null_mut()) };
        if set == -1 || set == 0 {
            return Err("device set");
        }
        Ok(Self {
            set,
            info: SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            },
        })
    }
    fn open(t: &Target) -> Result<Self> {
        Self::named(&t.instance)
    }
    fn named(id: &str) -> Result<Self> {
        let mut n = Self::empty()?;
        ok(
            unsafe {
                SetupDiOpenDeviceInfoW(n.set, os::wide(id).as_ptr(), null_mut(), 0, &mut n.info)
            },
            "recorded instance unavailable",
        )?;
        Ok(n)
    }
    fn interface(path: &[u16]) -> Result<Self> {
        let mut n = Self::empty()?;
        let mut iface = SP_DEVICE_INTERFACE_DATA {
            cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            ..Default::default()
        };
        ok(
            unsafe { SetupDiOpenDeviceInterfaceW(n.set, path.as_ptr(), 0, &mut iface) },
            "open interface identity",
        )?;
        let mut data = vec![0u64; 4096];
        let out = data
            .as_mut_ptr()
            .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
        unsafe {
            (*out).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        }
        ok(
            unsafe {
                SetupDiGetDeviceInterfaceDetailW(
                    n.set,
                    &iface,
                    out,
                    (data.len() * 8) as u32,
                    null_mut(),
                    &mut n.info,
                )
            },
            "interface owner",
        )?;
        Ok(n)
    }
    fn property(&self, key: &DEVPROPKEY, ty: DEVPROPTYPE) -> Result<Vec<u16>> {
        self.maybe_property(key, ty)?
            .ok_or("missing device property")
    }
    fn maybe_property(&self, key: &DEVPROPKEY, ty: DEVPROPTYPE) -> Result<Option<Vec<u16>>> {
        let mut buf = vec![0u16; 2048];
        let mut n = 0;
        let mut kind = 0;
        if unsafe {
            SetupDiGetDevicePropertyW(
                self.set,
                &self.info,
                key,
                &mut kind,
                buf.as_mut_ptr().cast(),
                (buf.len() * 2) as u32,
                &mut n,
                0,
            )
        } == 0
        {
            if unsafe { GetLastError() } == ERROR_NOT_FOUND {
                return Ok(None);
            }
            return Err("node property");
        }
        if kind != ty || n == 0 || n as usize > buf.len() * 2 || !n.is_multiple_of(2) {
            return Err("property type/length");
        }
        buf.truncate(n as usize / 2);
        Ok(Some(buf))
    }
    fn text(&self, key: &DEVPROPKEY) -> Result<String> {
        self.maybe_text(key)?.ok_or("missing device text")
    }
    fn maybe_text(&self, key: &DEVPROPKEY) -> Result<Option<String>> {
        let Some(b) = self.maybe_property(key, DEVPROP_TYPE_STRING)? else {
            return Ok(None);
        };
        if b.last() != Some(&0) || b[..b.len() - 1].contains(&0) {
            return Err("property termination");
        }
        string(&b).map(Some)
    }
    fn started(&self) -> Result<bool> {
        Ok(self.status()?.0)
    }
    fn status(&self) -> Result<(bool, bool)> {
        let mut status = 0;
        let mut problem = 0;
        if unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, self.info.DevInst, 0) }
            != CR_SUCCESS
        {
            return Err("no present devnode");
        }
        let pending = status & (DN_NEED_RESTART | DN_WILL_BE_REMOVED | DN_DEVICE_DISCONNECTED) != 0;
        if pending || matches!(problem, CM_PROB_DISABLED | CM_PROB_DISABLED_SERVICE) {
            return Err("device disabled or pending change");
        }
        Ok((
            status & (DN_STARTED | DN_HAS_PROBLEM) == DN_STARTED && problem == 0,
            status & DN_STARTED == 0
                && matches!(problem, CM_PROB_FAILED_INSTALL | CM_PROB_NOT_CONFIGURED),
        ))
    }
    fn binding(&self, t: &Target) -> Result<DriverState> {
        let mut parent = 0;
        if unsafe { CM_Get_Parent(&mut parent, self.info.DevInst, 0) } != CR_SUCCESS {
            return Err("unknown parent");
        }
        let c = self.property(&DEVPKEY_Device_ContainerId, DEVPROP_TYPE_GUID)?;
        if c.len() != 8 {
            return Err("bad device container");
        }
        let instance = node_id(self.info.DevInst)?;
        let parent = node_id(parent)?;
        let container = guid(unsafe { c.as_ptr().cast::<GUID>().read_unaligned() });
        if !identity::same_node(t, &instance, &parent, container) {
            return Ok(DriverState::Foreign);
        }
        // ERROR_NOT_FOUND for every package field is a possible consequence
        // of a class switch. Never treat malformed data or access errors as absence.
        let driver = match (
            self.maybe_text(&DEVPKEY_Device_DriverInfPath)?,
            self.maybe_text(&DEVPKEY_Device_DriverInfSection)?,
            self.maybe_text(&DEVPKEY_Device_DriverVersion)?,
            self.maybe_text(&DEVPKEY_Device_Service)?,
        ) {
            (Some(inf), Some(section), Some(v), Some(service)) => Some(Driver {
                inf,
                section,
                service,
                version: identity::version(&v)?,
            }),
            (None, None, None, service)
                if t.inbox()
                    && service.as_ref().is_none_or(|s| {
                        s.eq_ignore_ascii_case(&t.original.service)
                            || s.eq_ignore_ascii_case("winusb")
                    }) =>
            {
                None
            }
            _ => return Err("partial driver metadata"),
        };
        let (started, unconfigured) = self.status()?;
        Ok(Snapshot {
            instance: &instance,
            parent: &parent,
            container,
            driver: driver.as_ref(),
            class: guid(self.info.ClassGuid),
            started,
            unconfigured,
        }
        .classify(t))
    }
    fn require(&self, t: &Target, state: DriverState) -> Result<()> {
        if self.binding(t)? != state {
            return Err("device or binding changed");
        }
        Ok(())
    }
    fn inherited(t: &Target, d: &Driver) -> Result<Self> {
        // Build on an unclassified set first. The device then inherits the
        // class list, with NO global selected driver and no class write.
        let mut n = Self::empty()?;
        n.parameters(Source::Global(&d.inf))?;
        ok(
            unsafe { SetupDiBuildDriverInfoList(n.set, null_mut(), SPDIT_CLASSDRIVER) },
            "single INF list",
        )?;
        ok(
            unsafe {
                SetupDiOpenDeviceInfoW(
                    n.set,
                    os::wide(&t.instance).as_ptr(),
                    null_mut(),
                    DIOD_INHERIT_CLASSDRVS,
                    &mut n.info,
                )
            },
            "inherit signed driver list",
        )?;
        n.parameters(Source::Inherited(&d.inf))?;
        Ok(n)
    }
    fn parameters(&self, source: Source<'_>) -> Result<()> {
        let dev = if matches!(source, Source::Global(_)) {
            null()
        } else {
            &self.info as *const _
        };
        let mut p = SP_DEVINSTALL_PARAMS_W {
            cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32,
            ..Default::default()
        };
        ok(
            unsafe { SetupDiGetDeviceInstallParamsW(self.set, dev, &mut p) },
            "get install params",
        )?;
        if p.Flags & (DI_NEEDRESTART | DI_NEEDREBOOT) != 0
            || p.FlagsEx & (DI_FLAGSEX_INET_DRIVER | DI_FLAGSEX_DRIVERLIST_FROM_URL) != 0
        {
            return Err("unexpected driver source");
        }
        p.Flags |= DI_QUIETINSTALL;
        p.FlagsEx |= DI_FLAGSEX_NOUIONQUERYREMOVE | DI_FLAGSEX_ALLOWEXCLUDEDDRVS;
        if p.DriverPath[0] != 0 || p.Flags & DI_ENUMSINGLEINF != 0 {
            let Source::Inherited(base) = source else {
                return Err("unexpected INF");
            };
            if p.Flags & DI_ENUMSINGLEINF == 0
                || !string(&p.DriverPath)?
                    .eq_ignore_ascii_case(&string(&package::system_inf(base)?)?)
            {
                return Err("unexpected inherited INF");
            }
        }
        if let Source::Global(base) = source {
            p.Flags |= DI_ENUMSINGLEINF;
            let path = package::system_inf(base)?;
            if path.len() > p.DriverPath.len() {
                return Err("system INF path too long");
            }
            p.DriverPath[..path.len()].copy_from_slice(&path);
        } else if matches!(source, Source::Compatible) {
            p.FlagsEx |= DI_FLAGSEX_SEARCH_PUBLISHED_INFS;
        }
        ok(
            unsafe { SetupDiSetDeviceInstallParamsW(self.set, dev, &p) },
            "set driver source",
        )
    }
    fn build(&mut self) -> Result<()> {
        self.parameters(Source::Compatible)?;
        ok(
            unsafe { SetupDiBuildDriverInfoList(self.set, &mut self.info, SPDIT_COMPATDRIVER) },
            "staged driver candidates",
        )
    }
    fn candidate(&self, d: &Driver, list: u32) -> Result<SP_DRVINFO_DATA_V2_W> {
        let bus = if list == SPDIT_CLASSDRIVER && d.service != "winusb" {
            Some((
                self.property(&DEVPKEY_Device_HardwareIds, DEVPROP_TYPE_STRING_LIST)?,
                self.maybe_property(&DEVPKEY_Device_CompatibleIds, DEVPROP_TYPE_STRING_LIST)?
                    .unwrap_or_default(),
            ))
        } else {
            None
        };
        let mut found = None;
        for i in 0..512 {
            let mut a = SP_DRVINFO_DATA_V2_W {
                cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32,
                ..Default::default()
            };
            if unsafe { SetupDiEnumDriverInfoW(self.set, &self.info, list, i, &mut a) } == 0 {
                if unsafe { GetLastError() } != ERROR_NO_MORE_ITEMS {
                    return Err("enumerate compatible drivers");
                }
                return found.ok_or("exact signed package is not staged");
            }
            if a.DriverVersion != d.version || a.DriverType != list || a.Reserved == 0 {
                continue;
            }
            let mut p = SP_DRVINSTALL_PARAMS {
                cbSize: size_of::<SP_DRVINSTALL_PARAMS>() as u32,
                ..Default::default()
            };
            ok(
                unsafe { SetupDiGetDriverInstallParamsW(self.set, &self.info, &a, &mut p) },
                "driver flags",
            )?;
            if p.Flags & DNF_INF_IS_SIGNED == 0
                || p.Flags & (DNF_BAD_DRIVER | DNF_NODRIVER | DNF_INET_DRIVER | DNF_OLD_INET_DRIVER)
                    != 0
            {
                continue;
            }
            let mut buf = vec![0u64; 8192];
            let info = buf.as_mut_ptr().cast::<SP_DRVINFO_DETAIL_DATA_W>();
            let mut needed = 0u32;
            unsafe {
                (*info).cbSize = size_of::<SP_DRVINFO_DETAIL_DATA_W>() as u32;
            }
            ok(
                unsafe {
                    SetupDiGetDriverInfoDetailW(
                        self.set,
                        &self.info,
                        &a,
                        info,
                        (buf.len() * 8) as u32,
                        &mut needed,
                    )
                },
                "signed package detail",
            )?;
            let detail = unsafe { &*info };
            if !string(&detail.SectionName)?.eq_ignore_ascii_case(&d.section) {
                continue;
            }
            if list == SPDIT_CLASSDRIVER {
                // Read the flexible HardwareID member inside the allocated buffer.
                let off = core::mem::offset_of!(SP_DRVINFO_DETAIL_DATA_W, HardwareID);
                let needed = needed as usize;
                if needed < off || needed > buf.len() * 8 || !needed.is_multiple_of(2) {
                    return Err("invalid driver detail size");
                }
                let id = unsafe {
                    core::slice::from_raw_parts(
                        buf.as_ptr().cast::<u16>().add(off / 2),
                        (needed - off) / 2,
                    )
                };
                let Some(model) =
                    identity::model_id(id, detail.CompatIDsOffset, detail.CompatIDsLength)
                else {
                    continue;
                };
                if let Some((hardware, compat)) = &bus {
                    if !identity::bus_id(model, hardware) && !identity::bus_id(model, compat) {
                        continue;
                    }
                } else if !identity::matches_interface(
                    model,
                    &r"USB\MS_COMP_WINUSB".encode_utf16().collect::<Vec<_>>(),
                ) {
                    continue;
                }
            }
            if !package::matches(&detail.InfFileName, d)? {
                continue;
            }
            if found.replace(a).is_some() {
                return Err("ambiguous staged driver");
            }
        }
        Err("too many driver candidates")
    }
}
pub fn observe(t: &Target) -> DriverState {
    match Node::open(t) {
        Err(_) => DriverState::Absent,
        Ok(node) => node.binding(t).unwrap_or(DriverState::Transition),
    }
}
fn original(t: &Target) -> Result<Node> {
    let mut n = Node::open(t)?;
    n.require(t, DriverState::Original)?;
    n.build()?;
    n.candidate(&t.original, SPDIT_COMPATDRIVER)?;
    if t.inbox() {
        let path = interface(t.interface, Some(&t.instance))?;
        let owner = Node::interface(&path)?;
        if owner.info.DevInst != n.info.DevInst {
            return Err("USB interface owner changed");
        }
        owner.require(t, DriverState::Original)?;
    }
    Ok(n)
}
fn discovery(t: &Target) -> Result<Selection<'_>> {
    let original = original(t)?;
    let node = if t.inbox() {
        // A USBDevice-class devnode may not list any compatible Bluetooth
        // drivers. Prove the exact inverse list before ever switching classes.
        let restore = Node::inherited(t, &t.original)?;
        restore.candidate(&t.original, SPDIT_CLASSDRIVER)?;
        restore.require(t, DriverState::Original)?;
        let n = Node::inherited(t, &t.bridge)?;
        if n.info.DevInst != original.info.DevInst || restore.info.DevInst != original.info.DevInst
        {
            return Err("device changed during discovery");
        }
        n
    } else {
        original
    };
    let driver = node.candidate(
        &t.bridge,
        if t.inbox() {
            SPDIT_CLASSDRIVER
        } else {
            SPDIT_COMPATDRIVER
        },
    )?;
    node.require(t, DriverState::Original)?;
    Ok(Selection { node, t, driver })
}
pub fn preflight(t: &Target) -> Result<()> {
    if discovery(t)?.fresh()? != DriverState::Original {
        return Err("preflight changed");
    }
    Ok(())
}

struct Selection<'a> {
    t: &'a Target,
    node: Node,
    driver: SP_DRVINFO_DATA_V2_W,
}
impl Choice for Selection<'_> {
    fn fresh(&self) -> Result<DriverState> {
        let n = Node::open(self.t)?;
        if n.info.DevInst != self.node.info.DevInst {
            return Err("USB instance replaced");
        }
        n.binding(self.t)
    }
    fn select_class(&mut self) -> Result<()> {
        // The selected signed driver determines the class. Never write
        // SPDRP_CLASSGUID directly or alter a hardware/compatible ID.
        let n = &mut self.node;
        let token = self.driver.Reserved;
        let version = self.driver.DriverVersion;
        ok(
            unsafe { SetupDiSetSelectedDriverW(n.set, &mut n.info, &mut self.driver) },
            "select exact class driver",
        )?;
        let mut selected = SP_DRVINFO_DATA_V2_W {
            cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32,
            ..Default::default()
        };
        ok(
            unsafe { SetupDiGetSelectedDriverW(n.set, &n.info, &mut selected) },
            "read selected driver",
        )?;
        if selected.Reserved != token
            || selected.DriverType != SPDIT_CLASSDRIVER
            || selected.DriverVersion != version
        {
            return Err("driver selection changed");
        }
        self.driver = selected;
        Ok(())
    }
    fn install(&mut self) -> Result<()> {
        let mut reboot = 0;
        let changed = unsafe {
            DiInstallDevice(
                null_mut(),
                self.node.set,
                &self.node.info,
                &self.driver,
                0,
                &mut reboot,
            )
        };
        if reboot != 0 {
            return Err(super::registry::WAIT);
        }
        ok(changed, "driver change failed")
    }
}
pub fn select(t: &Target, from: DriverState, verify: impl Fn() -> Result<()>) -> Result<()> {
    let (mut selection, to) = if from == DriverState::Original {
        (discovery(t)?, DriverState::Bridge)
    } else {
        let mut node = if t.inbox() {
            Node::inherited(t, &t.original)?
        } else {
            Node::open(t)?
        };
        node.require(t, from)?;
        verify()?;
        if !t.inbox() {
            node.build()?;
        }
        // Restore by the exact signed compatible package recorded before
        // claim. Never substitute the highest-ranked available driver.
        let driver = node.candidate(
            &t.original,
            if t.inbox() {
                SPDIT_CLASSDRIVER
            } else {
                SPDIT_COMPATDRIVER
            },
        )?;
        (Selection { node, t, driver }, DriverState::Original)
    };
    switch::commit(&mut selection, from, t.inbox(), verify)?;
    drop(selection);
    let deadline = os::tick() + 6000;
    loop {
        if let Ok(n) = Node::open(t) {
            if n.binding(t) == Ok(to) && n.started() == Ok(true) {
                return Ok(());
            }
        }
        if os::tick() >= deadline {
            return Err("driver transition not confirmed");
        }
        unsafe { Sleep(100) }
    }
}

fn interface(class: u128, instance: Option<&str>) -> Result<Vec<u16>> {
    let class = GUID::from_u128(class);
    let instance = instance.map(os::wide);
    let id = instance.as_ref().map_or(null(), |s| s.as_ptr());
    let mut n = 0u32;
    if unsafe {
        CM_Get_Device_Interface_List_SizeW(&mut n, &class, id, CM_GET_DEVICE_INTERFACE_LIST_PRESENT)
    } != CR_SUCCESS
        || !(7..=16384).contains(&n)
    {
        return Err("missing device interface");
    }
    let mut v = vec![0u16; n as usize];
    if unsafe {
        CM_Get_Device_Interface_ListW(
            &class,
            id,
            v.as_mut_ptr(),
            n,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    } != CR_SUCCESS
    {
        return Err("query interface");
    }
    let len = identity::unique_path(&v)?.len();
    v.truncate(len);
    Ok(v)
}
fn file(path: &[u16], share: u32) -> Result<Handle> {
    Handle::take(unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            share,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            null_mut(),
        )
    })
}
fn radio_path(t: &Target) -> Result<Vec<u16>> {
    let path = interface(t.interface, Some(&t.instance))?;
    let n = Node::interface(&path)?;
    n.require(t, DriverState::Bridge)?;
    if !n.started()? {
        return Err("bridge not started");
    }
    Ok(path)
}
pub fn open_radio(t: &Target) -> Result<WinUsbRadio> {
    let path = radio_path(t)?;
    let f = file(&path, 0)?;
    if !identity::matches_interface(&path, &radio_path(t)?) {
        return Err("radio interface moved");
    }
    // A unique approved bridge is still bound and the adapter was opened
    // exclusively. WinUsbRadio takes ownership on success and on failure.
    unsafe { WinUsbRadio::from_preopened(ManuallyDrop::new(f).0, t.vid, t.pid) }
}
fn vhci_path() -> Result<Vec<u16>> {
    let path = interface(VHCI, None)?;
    let dev = Node::interface(&path)?;
    if !dev.started()?
        || guid(dev.info.ClassGuid) != USB
        || !dev
            .text(&DEVPKEY_Device_Service)?
            .eq_ignore_ascii_case("usbip2_ude")
        || !dev
            .text(&DEVPKEY_Device_DriverInfSection)?
            .eq_ignore_ascii_case("ude_Device")
        || !dev
            .property(&DEVPKEY_Device_HardwareIds, DEVPROP_TYPE_STRING_LIST)?
            .split(|&c| c == 0)
            .any(|v| {
                identity::matches_interface(
                    v,
                    &r"ROOT\USBIP_WIN2\UDE".encode_utf16().collect::<Vec<_>>(),
                )
            })
    {
        return Err("unrecognised virtual controller");
    }
    Ok(path)
}
pub fn controller() -> Result<Handle> {
    let path = vhci_path()?;
    let f = file(&path, FILE_SHARE_READ | FILE_SHARE_WRITE)?;
    if !identity::matches_interface(&path, &vhci_path()?) {
        return Err("virtual controller moved");
    }
    Ok(f)
}

// Check only the selected virtual host's own root hub and its children.
// The USB/IP handshake alone says nothing about a Bluetooth driver starting.
fn children(parent: u32) -> Result<Vec<u32>> {
    let mut ids = Vec::new();
    let mut child = 0;
    let mut rc = unsafe { CM_Get_Child(&mut child, parent, 0) };
    while rc == CR_SUCCESS {
        if ids.len() >= 256 || ids.contains(&child) {
            return Err("ambiguous host topology");
        }
        ids.push(child);
        let prev = child;
        rc = unsafe { CM_Get_Sibling(&mut child, prev, 0) };
    }
    if rc != CR_NO_SUCH_DEVNODE {
        return Err("incomplete host topology");
    }
    Ok(ids)
}
pub(super) fn virtual_started(t: &Target, port: u32) -> Result<bool> {
    let host = Node::interface(&vhci_path()?)?;
    let mut found = false;
    for hub in children(host.info.DevInst)? {
        if !node_id(hub)?
            .to_ascii_uppercase()
            .starts_with(r"USB\ROOT_HUB")
        {
            continue;
        }
        for dev in children(hub)? {
            let id = node_id(dev)?;
            if !id
                .to_ascii_uppercase()
                .starts_with(&format!("USB\\VID_{:04X}&PID_{:04X}", t.vid, t.pid))
            {
                continue;
            }
            let n = Node::named(&id)?;
            if n.info.DevInst != dev {
                return Err("virtual node changed");
            }
            if identity::virtual_match(
                t,
                port,
                &id,
                &n.property(&DEVPKEY_Device_LocationPaths, DEVPROP_TYPE_STRING_LIST)?,
                guid(n.info.ClassGuid) == BLUETOOTH,
                &n.text(&DEVPKEY_Device_Service)?,
                n.started()?,
            ) {
                if found {
                    return Err("two virtual Bluetooth radios on port");
                }
                found = true;
            }
        }
    }
    Ok(found)
}
pub fn verify_virtual(t: &Target, port: u32, stop: &Handle, worker: &Handle) -> Result<()> {
    let start = os::tick();
    loop {
        if os::wait(&[stop.0, worker.0], 0)?.is_some() {
            return Err("startup aborted");
        }
        if virtual_started(t, port) == Ok(true) {
            return Ok(());
        }
        if os::tick() - start >= 8000 {
            return Err("virtual Bluetooth stack not ready");
        }
        os::wait(&[stop.0, worker.0], 200)?;
    }
}
