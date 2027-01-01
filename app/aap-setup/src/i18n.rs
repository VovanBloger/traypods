//! The language travels with the single, optional review argument. Selection
//! never grants permission, adds an unattended mode or reads a user config as admin.
include!("../../locales/runtime.rs");

use crate::{
    engine::{Fault, Res},
    handoff::Review,
};

pub(crate) fn select(arg: Option<&[u8]>) -> Res<Option<&[u8]>> {
    Language::WINDOWS.apply();
    let Some(raw) = arg.filter(|a| a.starts_with(b"--lang=")) else {
        // A standalone launch or the original review argument. The existing
        // handoff router still rejects malformed arguments and non-admin reviews.
        return Ok(arg);
    };
    let (flag, tail) = raw
        .split_at_checked(b"--lang=en".len())
        .ok_or(Fault::Conflict)?;
    let lang = core::str::from_utf8(&flag[2..])
        .ok()
        .and_then(Language::parse)
        .ok_or(Fault::Conflict)?;
    let review = match tail {
        [] => None,
        [b':', data @ ..] if Review::parse(data).is_some() => Some(data),
        _ => return Err(Fault::Conflict),
    };
    lang.apply();
    Ok(review)
}

pub(crate) fn for_elevation(review: &str) -> Res<alloc::string::String> {
    let mut token = wizard_argument();
    if !review.is_empty() {
        Review::parse(review.as_bytes()).ok_or(Fault::Conflict)?;
        token.push(':');
        token.push_str(review);
    }
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff;
    #[test]
    fn setup_language_survives_uac_without_granting_permission() {
        let review = Review::new(b"selected test device", None)
            .unwrap()
            .argument();
        for (lang, code) in [(Language::RU, "ru"), (Language::EN, "en")] {
            let token = format!("--lang={code}");
            assert_eq!(select(Some(token.as_bytes())), Ok(None));
            assert_eq!(active() + 1, lang.0);
            assert_eq!(for_elevation("").unwrap(), token);
            let elevated = for_elevation(&review).unwrap();
            assert_eq!(elevated, format!("{token}:{review}"));
            let arg = select(Some(elevated.as_bytes())).unwrap();
            assert_eq!(arg, Some(review.as_bytes()));
            assert_eq!(active() + 1, lang.0);
            assert!(matches!(handoff::route(arg, false), Err(Fault::Permission)));
            let id = handoff::route(arg, true).unwrap().unwrap();
            assert_eq!(id.argument(), review);
            assert_eq!(handoff::existing(Some(id)), Err(Fault::Conflict));
            assert!(id.require_manual(b"selected test device").is_ok());
            assert!(id.require_manual(b"another test device").is_err());
        }
        assert_eq!(select(None), Ok(None));
        assert_eq!(active(), 0);
        assert_eq!(select(Some(review.as_bytes())), Ok(Some(review.as_bytes())));
    }
    #[test]
    fn setup_language_accepts_only_an_exact_locale_and_optional_review() {
        for arg in [
            "--lang=",
            "--lang=r",
            "--lang=EN",
            "--lang=xx",
            "--lang=en-US",
            "--lang=ru:",
            "--lang=en --install",
            "--lang=ru:--lang=en",
            "--lang=en:--review-v1=0123",
            "--lang=ru:--remove",
            "--uninstall",
            "--lang=ru\0",
            "--lang=ру",
            "--lang=en\n",
            "--lang=en:\"",
        ] {
            assert!(
                select(Some(arg.as_bytes()))
                    .and_then(|a| handoff::route(a, true))
                    .is_err(),
                "{arg}"
            );
            assert!(for_elevation(arg).is_err());
        }
    }
    #[test]
    fn setup_language_matches_the_compiled_catalog() {
        for (i, (_, _, flag)) in PACKS.iter().enumerate() {
            let language = Language::parse(flag.trim_start()).unwrap();
            language.apply();
            let token = wizard_argument();
            let arg = select(Some(token.as_bytes())).unwrap();
            assert!(arg.is_none());
            assert_eq!(active() as usize, i);
            assert!(tr!(PairCount, 7).contains('7'));
            assert!(tr!(UpgradeBody).contains("USB"));
            for warning in [tr!(InstallRisk), tr!(Consent)] {
                assert!(warning.contains("Bluetooth") && warning.contains("USB"));
            }
            assert!(tr!(InstallDetails).contains("WinUSB"));
            assert!(tr!(InstallDetails).contains("USB 3.0"));
            assert!(tr!(UpgradeBody).contains("0.9.7.4"));
            assert!(tr!(UpgradeBody).contains("0.9.8.1"));
            assert!(tr!(RestoreUsbTitle).contains("0.9.7.4"));
            assert!(tr!(ResumeBody).contains("Bluetooth"));
            assert!(tr!(RecoveryBody).contains("Bluetooth"));
            assert_ne!(tr!(ShowDetails), tr!(HideDetails));
            assert!(tr!(ErrorReboot).contains("AirPods"));
            assert!(!tr!(ErrorReboot).contains("USBip"));
        }
        Language::EN.apply();
        assert_eq!(tr!(ConfirmAction), "Install module");
        assert_eq!(tr!(ResumeAction), "Resume setup");
        assert_eq!(tr!(ShowDetails), "Show details");
        Language::RU.apply();
        assert_eq!(tr!(ConfirmAction), "Установить модуль");
        assert_eq!(tr!(ResumeAction), "Продолжить установку");
        assert_eq!(tr!(ShowDetails), "Подробнее");
    }
}
