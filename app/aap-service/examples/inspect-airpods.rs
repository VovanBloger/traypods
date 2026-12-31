//! No service control, driver binding, device I/O, audio or persistent profile.
use std::ptr::null;
use traypods_aap_service::{local_inventory, Enrollment};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{GetLastError, ERROR_SERVICE_DOES_NOT_EXIST},
        System::Services::*,
    },
};

fn main() -> Result<(), &'static str> {
    let mut clear = true;
    unsafe {
        let scm = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return Err("cannot query SCM");
        }
        for (label, name) in [
            ("TrayPodsAap", w!("TrayPodsAap")),
            ("usbip2_filter", w!("usbip2_filter")),
            ("usbip2_ude", w!("usbip2_ude")),
        ] {
            let h = OpenServiceW(scm, name, SERVICE_QUERY_STATUS);
            let status = if h.is_null() {
                if GetLastError() == ERROR_SERVICE_DOES_NOT_EXIST {
                    "absent"
                } else {
                    clear = false;
                    "unknown"
                }
            } else {
                clear = false;
                let mut s = SERVICE_STATUS::default();
                let ok = QueryServiceStatus(h, &mut s);
                CloseServiceHandle(h);
                if ok == 0 {
                    "unknown"
                } else if s.dwCurrentState == SERVICE_RUNNING {
                    "running"
                } else {
                    "present"
                }
            };
            println!("{label}={status}");
        }
        CloseServiceHandle(scm);
    }
    let inventory = local_inventory()?;
    println!("eligible_stereo_rows={}", inventory.choices().len());
    let mut usable = false;
    for row in inventory.choices() {
        let e = Enrollment::parse(&row.plan())?;
        let (vid, pid) = e.usb();
        let check = e.check_staged_pair();
        println!(
            "USB {vid:04X}:{pid:04X}  original={}  bridge={}  candidates={check:?}",
            e.adapter().1,
            e.adapter().2
        );
        usable |= check.is_ok();
    }
    if !clear {
        return Err("existing component or unknown owner; installation blocked");
    }
    if !usable {
        return Err("no validated driver pair");
    }
    println!("Read-only candidate check passed. Setup still requires separate verification.");
    Ok(())
}
