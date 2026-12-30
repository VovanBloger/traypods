//! The tray is portable. A folder change is a user-confirmed copy plus a
//! verified handoff; no destination path is ever accepted on the command line.
mod dialog;
mod files;
#[cfg(not(feature = "models-local"))]
pub(crate) mod first;
#[cfg(test)]
mod tests;

use crate::{
    os, startup,
    update::{
        self,
        install::{self, Signal},
        CURRENT,
    },
};
use alloc::string::String;

use files::{target, Files};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Error {
    Picker,
    Same,
    Path,
    Access,
    Source,
    Occupied,
    Models,
    Startup,
}

impl Error {
    pub(crate) fn message(&self) -> &'static str {
        match self {
            Self::Picker => "Не удалось открыть выбор папки",
            Self::Same => "TrayPods уже в этой папке",
            Self::Path => "Выберите локальную папку с коротким путём",
            Self::Access => "Нужна папка с доступом на запись",
            Self::Source => "Проверьте доступ к EXE и настройкам",
            Self::Occupied => "Папка занята. Выберите пустую",
            Self::Models => "Не удалось скопировать модели",
            Self::Startup => "Проверьте ярлык в автозагрузке",
        }
    }
}

// Shell extensions can remain loaded after cancelling a dialog. Run all
// Explorer integration in a disposable copy of this same executable. There
// is no listener and no path argument. Its only response goes to our pipe.
type Selection = Result<Option<String>, Error>;
pub(crate) type Picker = crate::child::Child;
const CHOOSE: &str = "--choose-folder";
const REVEAL: &str = "--reveal-file";

pub(crate) fn select(change: bool) -> Option<Picker> {
    Picker::open(
        &os::executable()?,
        &[if change { CHOOSE } else { REVEAL }],
        false,
    )
}

pub(crate) fn selection(bytes: Option<alloc::vec::Vec<u8>>) -> Selection {
    match bytes {
        Some(b) if b == [0] => Ok(None),
        Some(b) if b.len() <= 4 * 260 => {
            let dir = String::from_utf8(b).map_err(|_| Error::Path)?;
            if dir.len() <= 3 || !files::valid(&dir) {
                return Err(Error::Path);
            }
            Ok(Some(dir)) // validated again by Files::prepare before any writes
        }
        _ => Err(Error::Picker),
    }
}

pub(crate) fn helper(args: &[String]) -> Option<i32> {
    let [action] = args else {
        return None;
    };
    let change = match action.as_str() {
        CHOOSE => true,
        REVEAL => false,
        _ => return None,
    };
    let ok = update::send_bytes(|| dialog::response(change));
    Some(if ok { 0 } else { 13 })
}

pub(crate) struct Move {
    previous: String,
    files: Files,
    signal: Signal,
}

impl Move {
    pub(crate) fn prepare(dir: String) -> Result<Self, Error> {
        let previous = install::destination().ok_or(Error::Source)?;
        if !matches!(startup::current(), startup::State::Off | startup::State::On) {
            return Err(Error::Startup);
        }
        let signal = Signal::new().ok_or(Error::Source)?;
        let files = Files::prepare(&previous, dir)?;
        Ok(Self {
            previous,
            files,
            signal,
        })
    }

    fn started(&self) -> bool {
        let Some((exe, _locked)) = self.files.locked_exe() else {
            return false;
        };
        let ticket = self.signal.ticket;
        let Some(child) = install::launch(exe, &format!("--relocated {ticket} {CURRENT}")) else {
            return false;
        };
        self.signal
            .confirmed(&child, || startup::redirect(exe, ticket))
    }

    pub(crate) fn finish(mut self) -> i32 {
        if self.started() {
            self.files.commit();
            return 0;
        }
        drop(self.files);
        if install::launch(&self.previous, "--move-failed").is_some() {
            10
        } else {
            11
        }
    }
}

pub(crate) enum Restart {
    Update(update::Handoff),
    Move(Move),
}
impl Restart {
    pub(crate) fn finish(self) -> i32 {
        match self {
            Self::Update(handoff) => handoff.finish(),
            Self::Move(movement) => movement.finish(),
        }
    }
}
