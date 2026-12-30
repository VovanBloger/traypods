//! Only the picker's short-lived STA runs a nested message loop. The audio
//! and hotkey loop keeps processing notifications while the user browses.
use super::{target, Error, Selection};
use crate::{
    audio::Apartment,
    com::{invoke, Object, Raw},
    os::{self, wide},
};
use alloc::string::String;
use core::ptr::{null, null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::Com::CoTaskMemFree,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

// Select the running file, including when the user renamed the download.
fn reveal() -> bool {
    let Some(path) = os::executable() else {
        return false;
    };
    unsafe {
        let id = ILCreateFromPathW(wide(&path).as_ptr());
        if id.is_null() {
            return false;
        }
        let ok = SHOpenFolderAndSelectItems(id, 0, null(), 0) >= 0;
        CoTaskMemFree(id.cast());
        ok
    }
}

fn picker() -> Option<Object> {
    let dialog = Object::create(
        0xdc1c5a9c_e88a_4dde_a5a1_60f82a20aef7,
        0xd57c7288_d4ad_4768_be02_9d969532d960,
    )?;
    unsafe {
        // IFileDialog::GetOptions, SetOptions, SetTitle and SetOkButtonLabel.
        let mut options = 0u32;
        if invoke!(dialog,10,*mut u32=>&mut options) < 0 {
            return None;
        }
        options |= FOS_PICKFOLDERS
            | FOS_FORCEFILESYSTEM
            | FOS_PATHMUSTEXIST
            | FOS_NOCHANGEDIR
            | FOS_DONTADDTORECENT;
        if invoke!(dialog,9,u32=>options) < 0
            || invoke!(dialog,17,*const u16=>w!("Выберите папку для TrayPods")) < 0
            || invoke!(dialog,18,*const u16=>w!("Выбрать папку")) < 0
        {
            return None;
        }
    }
    Some(dialog)
}

fn path(dialog: &Object) -> Option<String> {
    let mut item = null_mut();
    let mut path = null_mut();
    unsafe {
        // IFileDialog::GetResult and IShellItem::GetDisplayName.
        let item = Object::owned(invoke!(dialog,20,*mut Raw=>&mut item), item)?;
        if invoke!(item,5,i32=>SIGDN_FILESYSPATH,*mut *mut u16=>&mut path) < 0 || path.is_null() {
            return None;
        }
        shell_path(path)
    }
}

// Both Shell APIs return a CoTaskMem-allocated, nul-terminated path.
unsafe fn shell_path(path: *mut u16) -> Option<String> {
    if path.is_null() {
        return None;
    }
    let mut len = 0;
    while len < MAX_PATH as usize && *path.add(len) != 0 {
        len += 1;
    }
    let out = String::from_utf16(core::slice::from_raw_parts(path, len)).ok();
    CoTaskMemFree(path.cast());
    out.filter(|_| len < MAX_PATH as usize)
}

#[cfg(not(feature = "models-local"))]
pub(super) fn suggested(create: bool) -> Option<String> {
    let mut path = null_mut();
    let flags = if create {
        KF_FLAG_CREATE
    } else {
        KF_FLAG_DONT_VERIFY
    };
    unsafe {
        if SHGetKnownFolderPath(
            &FOLDERID_UserProgramFiles,
            flags as u32,
            null_mut(),
            &mut path,
        ) < 0
        {
            return None;
        }
        let base = shell_path(path)?;
        Some(format!(r"{}\TrayPods", base.trim_end_matches('\\')))
    }
}

pub(super) fn response(change: bool) -> Option<alloc::vec::Vec<u8>> {
    let _sta = Apartment::enter()?;
    if !change {
        return reveal().then(|| vec![0]);
    }
    loop {
        match choose() {
            Ok(Some(dir)) => return Some(dir.into_bytes()),
            Ok(None) => return Some(vec![0]),
            Err(e) => {
                if unsafe {
                    MessageBoxW(
                        null_mut(),
                        wide(e.message()).as_ptr(),
                        w!("TrayPods · Папка не изменена"),
                        MB_RETRYCANCEL | MB_ICONINFORMATION | MB_SETFOREGROUND,
                    )
                } != IDRETRY
                {
                    return Some(vec![0]);
                }
            }
        }
    }
}

pub(super) fn browse(owner: HWND) -> Selection {
    let dialog = picker().ok_or(Error::Picker)?;
    let result = unsafe { invoke!(dialog,3,HWND=>owner) };
    if result == 0x800704c7u32 as i32 {
        return Ok(None);
    } // user cancelled
    if result < 0 {
        return Err(Error::Picker);
    }
    let chosen = path(&dialog).ok_or(Error::Path)?;
    drop(dialog);
    let exe = os::executable().ok_or(Error::Source)?;
    target(&exe, &chosen).map(Some)
}

fn choose() -> Selection {
    let Some(dir) = browse(null_mut())? else {
        return Ok(None);
    };
    let exe = os::executable().ok_or(Error::Source)?;
    let from = exe.rsplit_once('\\').ok_or(Error::Source)?.0;
    let prompt = wide(&format!(
        "Перенести TrayPods в эту папку?\n\n{dir}\n\n\
         Приложение перезапустится с вашими настройками и моделями. Если автозагрузка включена, ярлык будет обновлён.\n\n\
         Выбирайте личную папку. Настройки могут содержать данные устройств.\n\n\
         Резервная копия останется здесь\n{from}"
    ));
    let answer = unsafe {
        MessageBoxW(
            null_mut(),
            prompt.as_ptr(),
            w!("TrayPods · Перенос приложения"),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND,
        )
    };
    if answer == 0 {
        return Err(Error::Picker);
    }
    Ok((answer == IDYES).then_some(dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_picker_is_folder_only_without_showing_a_dialog() {
        let _sta = Apartment::enter().unwrap();
        let d = picker().unwrap();
        let mut opts = 0u32;
        assert_eq!(unsafe { invoke!(d,10,*mut u32=>&mut opts) }, 0);
        let required = FOS_PICKFOLDERS
            | FOS_FORCEFILESYSTEM
            | FOS_PATHMUSTEXIST
            | FOS_NOCHANGEDIR
            | FOS_DONTADDTORECENT;
        assert_eq!(opts & required, required);
    }
}
