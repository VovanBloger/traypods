//! First manual launch only. Closing the dialog is a no-op. The launcher
//! never handles audio, the resident tray never hosts Explorer, and no CLI
//! argument can specify an installation folder or consent to autostart.
mod window;

use super::{dialog, files::Files, Error};
use crate::{
    os::{self, wide, Handle},
    prefs::{self, Settings},
    startup,
    update::{
        install::{self, Signal, Temporary},
        CURRENT,
    },
};
use alloc::string::String;
use core::ptr::null_mut;
use windows_sys::{
    core::w,
    Win32::{Foundation::*, Storage::FileSystem::*, UI::WindowsAndMessaging::*},
};

fn matches_file(pattern: &str) -> bool {
    let mut info = WIN32_FIND_DATAW::default();
    unsafe {
        let h = FindFirstFileW(wide(pattern).as_ptr(), &mut info);
        if h == INVALID_HANDLE_VALUE {
            return false;
        }
        FindClose(h);
        true
    }
}

// Older portable releases only wrote the INI on the first settings change.
// An update leaves a versioned backup even when no models were downloaded.
pub(super) fn fresh(exe: &str) -> bool {
    let Some((base, _)) = exe.rsplit_once('\\') else {
        return false;
    };
    for file in [prefs::FILE, "Mini2.ini"] {
        if unsafe { GetFileAttributesW(wide(&format!(r"{base}\{file}")).as_ptr()) }
            != INVALID_FILE_ATTRIBUTES
        {
            return false;
        }
    }
    !matches_file(&format!("{exe}.v*.bak")) && !matches_file(&format!(r"{base}\Models\*.tpmesh"))
}

pub(crate) fn needed(args: &[String]) -> Option<String> {
    if !args.is_empty() {
        return None;
    }
    let exe = os::executable()?;
    (fresh(&exe) && startup::current() != startup::State::On).then_some(exe)
}

struct Plan {
    files: Option<Files>,
    signal: Signal,
    autorun: bool,
}

impl Plan {
    fn prepare(exe: &str, dir: Option<String>, autorun: bool) -> Result<Self, Error> {
        if autorun && startup::current() != startup::State::Off {
            return Err(Error::Startup);
        }
        if (autorun || dir.is_some()) && install::destination().as_deref() != Some(exe) {
            return Err(Error::Source);
        }
        let signal = Signal::new().ok_or(Error::Source)?;
        let files = match dir {
            Some(path) => Some(Files::install(exe, path)?),
            None => None,
        };
        Ok(Self {
            files,
            signal,
            autorun,
        })
    }

    fn start(&mut self, source: &str) -> bool {
        let (exe, _lock) = if let Some(files) = &self.files {
            let Some((exe, guard)) = files.locked_exe() else {
                return false;
            };
            (exe, Some(guard))
        } else {
            let locked = install::regular(source, FILE_SHARE_READ);
            if self.autorun && locked.is_none() {
                return false;
            }
            (source, locked)
        };
        let args = format!("--installed {} {CURRENT}", self.signal.ticket);
        let Some(child) = install::launch(exe, &args) else {
            return false;
        };
        if !self.signal.confirmed(&child, || true) {
            return false;
        }
        // Never replace a profile saved by the new process, or a shortcut
        // created while it was starting. Optional failures leave a working tray.
        let startup_failed = self.autorun && !startup::opt_in(exe);
        if let Some(files) = &mut self.files {
            files.commit();
        } else if !remember_portable(source) {
            notice("TrayPods запущен. Сохранить настройки рядом с EXE не удалось. При следующем запуске выбор папки может появиться снова.");
        }
        if startup_failed {
            notice("TrayPods запущен. Не удалось добавить его в автозагрузку. Проверьте ярлык TrayPods и повторите попытку в настройках.");
        }
        true
    }
}

pub(super) fn remember_portable(exe: &str) -> bool {
    let Some((base, _)) = exe.rsplit_once('\\') else {
        return false;
    };
    let path = format!(r"{base}\{}", prefs::FILE);
    os::exists(&path)
        || Temporary::save(path, Settings::default().encode().as_bytes())
            .map(Temporary::keep)
            .is_some()
}

fn notice(text: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            w!("TrayPods"),
            MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
        );
    }
}

pub(crate) fn run(exe: String, lock: Handle) -> i32 {
    let mut plan = match window::show(&exe) {
        Ok(Some(plan)) => plan,
        Ok(None) => return 0,
        Err(()) => {
            notice("Не удалось открыть окно установки TrayPods.");
            return 7;
        }
    };
    drop(lock);
    if plan.start(&exe) {
        return 0;
    }
    drop(plan);
    notice("Не удалось запустить TrayPods. Откройте исходный файл и попробуйте ещё раз.");
    11
}
