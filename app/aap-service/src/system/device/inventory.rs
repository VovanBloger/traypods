//! Read-only input to the setup dialog. Not linked into the host service.
use super::*;
use crate::preparation::{self, Choice as Draft, Inventory, Radio};
use windows_sys::core::w;

fn ids() -> Result<Vec<u16>> {
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    for _ in 0..3 {
        let mut size = 0u32;
        if unsafe { CM_Get_Device_ID_List_SizeW(&mut size, w!("BTHENUM"), flags) } != CR_SUCCESS
            || !(1..=131072).contains(&size)
        {
            return Err("cannot size local stereo inventory");
        }
        let mut buf = vec![0u16; size as usize];
        match unsafe { CM_Get_Device_ID_ListW(w!("BTHENUM"), buf.as_mut_ptr(), size, flags) } {
            CR_BUFFER_SMALL => continue,
            CR_SUCCESS if buf.last() == Some(&0) => return Ok(buf),
            _ => return Err("cannot read local stereo inventory"),
        }
    }
    Err("inventory changing")
}

fn physical_parent(mut dev: u32) -> Result<Node> {
    for _ in 0..8 {
        let mut up = 0;
        if unsafe { CM_Get_Parent(&mut up, dev, 0) } != CR_SUCCESS {
            return Err("no radio ancestor");
        }
        let id = node_id(up)?;
        if id.to_ascii_uppercase().starts_with(r"USB\") {
            let radio = Node::named(&id)?;
            if radio.info.DevInst != up
                || guid(radio.info.ClassGuid) != BLUETOOTH
                || !radio.started()?
            {
                return Err("invalid radio ancestor");
            }
            return Ok(radio);
        }
        dev = up;
    }
    Err("no local USB Bluetooth ancestor")
}

fn row(id: &str, sid: &str, winusb: u64) -> Result<Draft> {
    let endpoint = Node::named(id)?;
    if !endpoint.started()? || !node_id(endpoint.info.DevInst)?.eq_ignore_ascii_case(id) {
        return Err("stereo endpoint unavailable");
    }
    let radio = physical_parent(endpoint.info.DevInst)?;
    let mut parent = 0;
    if unsafe { CM_Get_Parent(&mut parent, radio.info.DevInst, 0) } != CR_SUCCESS {
        return Err("radio parent missing");
    }
    let c = radio.property(&DEVPKEY_Device_ContainerId, DEVPROP_TYPE_GUID)?;
    if c.len() != 8 {
        return Err("invalid radio container");
    }
    let radio = Radio {
        instance: node_id(radio.info.DevInst)?,
        parent: node_id(parent)?,
        container: guid(unsafe { c.as_ptr().cast::<GUID>().read_unaligned() }),
        inf: radio.text(&DEVPKEY_Device_DriverInfPath)?,
        section: radio.text(&DEVPKEY_Device_DriverInfSection)?,
        service: radio.text(&DEVPKEY_Device_Service)?,
        version: identity::version(&radio.text(&DEVPKEY_Device_DriverVersion)?)?,
        winusb,
    };
    Draft::build(radio, id, sid)
}
pub fn discover(sid: &str) -> Result<Inventory> {
    let mut inventory = Inventory::default();
    let list = ids()?;
    let version = package::inbox_version()?;
    for raw in list.split(|&x| x == 0).take_while(|x| !x.is_empty()) {
        let id = String::from_utf16(raw).map_err(|_| "invalid PnP text")?;
        if preparation::stereo(&id).is_none() {
            continue;
        }
        // Never fall back to the first USB radio. Only rows with proven ancestry
        // can be offered. Failure on a different row never redirects a selection.
        if let Ok(draft) = row(&id, sid, version) {
            inventory.add(draft)?;
        }
    }
    Ok(inventory)
}
