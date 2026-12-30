use super::{files::Files, target, Error};
use core::sync::atomic::{AtomicU32, Ordering};
use std::{
    fs,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const LOCAL: &[u8] = include_bytes!("../../../examples/studio-4.traypods");

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn sample(test: impl FnOnce(&str, &Path)) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "TrayPods Место-{}-{}-{}",
        std::process::id(),
        crate::os::clock(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    let root = Temp(dir);
    let old = root.0.join("Мои загрузки");
    fs::create_dir(&old).unwrap();
    let exe = old.join("TrayPods (1).exe");
    fs::write(&exe, b"MZ sample (never executed)").unwrap();
    test(exe.to_str().unwrap(), &root.0);
}

#[test]
fn chooses_an_empty_folder_or_dedicated_child_and_refuses_collisions() {
    sample(|exe, base| {
        let app = base.join("TrayPods");
        assert_eq!(
            target(exe, base.to_str().unwrap()).unwrap(),
            app.to_str().unwrap()
        );
        fs::create_dir(&app).unwrap();
        let selected = app.to_str().unwrap();
        assert_eq!(target(exe, selected).unwrap(), selected);
        let custom = base.join("Мой звук 🐧");
        fs::create_dir(&custom).unwrap();
        assert_eq!(
            target(exe, custom.to_str().unwrap()).unwrap(),
            custom.to_str().unwrap()
        );
        let current = Path::new(exe).parent().unwrap();
        assert_eq!(target(exe, current.to_str().unwrap()), Err(Error::Same));
        let models = current.join("Models");
        fs::create_dir(&models).unwrap();
        assert_eq!(target(exe, models.to_str().unwrap()), Err(Error::Path));
        let other = app.join("other.ini");
        fs::write(&other, b"user data").unwrap();
        assert_eq!(target(exe, selected), Err(Error::Occupied));
        assert_eq!(target(exe, base.to_str().unwrap()), Err(Error::Occupied));
        assert!(matches!(
            Files::prepare(exe, selected.into()),
            Err(Error::Occupied)
        ));
        assert_eq!(fs::read(other).unwrap(), b"user data");
    });
}

#[test]
fn rejects_nonlocal_ambiguous_and_oversize_paths() {
    sample(|exe, base| {
        for bad in [
            r"\\server\share",
            r"\\?\C:\folder",
            r"C:relative",
            r"..\test",
            r"C:\a\..\b",
            r"C:\wrong:stream",
            r"C:\file. ",
            r"C:\folder\\test",
            "C:\\\u{202e}spoof",
            "C:\\zero\0invalid",
            "C:/docs",
        ] {
            assert_eq!(target(exe, bad), Err(Error::Path));
        }
        assert!(matches!(
            Files::prepare(exe, format!(r"{}\{}", base.display(), "X".repeat(240))),
            Err(Error::Path)
        ));
    });
}

#[test]
fn copies_settings_local_models_and_only_recognized_files() {
    sample(|exe, base| {
        let src = Path::new(exe).parent().unwrap();
        for (name, bytes) in [
            ("TrayPods.ini", &b"cycle + hotkeys\r\n"[..]),
            ("Mini2.ini", b"private fixture"),
            ("Акустика.traypods", LOCAL),
            ("notes.traypods", b"invalid"),
            ("bluetooth-status.json", b"volatile"),
            ("other.exe", b"unknown"),
            ("TrayPods.exe.v0.bak", b"previous"),
        ] {
            fs::write(src.join(name), bytes).unwrap();
        }
        fs::create_dir(src.join("Models")).unwrap();
        fs::write(src.join("Models").join("untrusted.tpmesh"), b"bad").unwrap();
        let dst = base.join("Мои наушники");
        let mut files = Files::prepare(exe, dst.to_str().unwrap().into()).unwrap();
        let (next, lock) = files.locked_exe().unwrap();
        assert_eq!(Path::new(next), dst.join("TrayPods.exe"));
        assert!(fs::write(next, b"replace").is_err());
        drop(lock);
        files.commit();
        drop(files);
        assert_eq!(fs::read_dir(&dst).unwrap().count(), 4);
        for name in ["TrayPods.ini", "Mini2.ini", "Акустика.traypods"] {
            assert_eq!(
                fs::read(src.join(name)).unwrap(),
                fs::read(dst.join(name)).unwrap()
            );
        }
        assert_eq!(
            fs::read(exe).unwrap(),
            fs::read(dst.join("TrayPods.exe")).unwrap()
        );
    });
}

#[test]
fn recovery_discards_only_unchanged_files_we_created() {
    sample(|exe, base| {
        let src = Path::new(exe).parent().unwrap();
        let dst = base.join("Test desk");
        fs::write(src.join("TrayPods.ini"), b"saved").unwrap();
        let prepare = || Files::prepare(exe, dst.to_str().unwrap().into()).unwrap();
        drop(prepare());
        assert!(!dst.exists());
        fs::create_dir(&dst).unwrap();
        drop(prepare());
        assert!(dst.is_dir() && fs::read_dir(&dst).unwrap().count() == 0);
        let files = prepare();
        fs::write(dst.join("TrayPods.exe"), b"changed").unwrap();
        assert!(files.locked_exe().is_none());
        fs::write(dst.join("leave-me"), b"unrelated").unwrap();
        drop(files);
        assert!(!dst.join("TrayPods.ini").exists());
        assert_eq!(fs::read(dst.join("TrayPods.exe")).unwrap(), b"changed");
        assert_eq!(fs::read(dst.join("leave-me")).unwrap(), b"unrelated");
        assert!(Path::new(exe).exists());
    });
}

#[test]
fn unsafe_or_inaccessible_profile_does_not_leave_a_partial_install() {
    sample(|exe, base| {
        let src = Path::new(exe).parent().unwrap();
        let dst = base.join("TrayPods");
        let user = src.join("TrayPods.ini");
        let profile = src.join("Mini2.ini");
        fs::write(&user, b"settings").unwrap();
        fs::write(&profile, b"private").unwrap();
        let fail = || {
            assert!(matches!(
                Files::prepare(exe, dst.to_str().unwrap().into()),
                Err(Error::Source)
            ));
            assert!(!dst.exists());
            assert_eq!(fs::read(&user).unwrap(), b"settings");
        };
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&profile)
            .unwrap();
        fail();
        drop(lock);
        fs::hard_link(&profile, src.join("alias.ini")).unwrap();
        fail();
        assert_eq!(fs::read(&profile).unwrap(), b"private");
    });
}

#[test]
fn a_locked_local_model_cancels_transfer_but_does_not_disable_other_models() {
    sample(|exe, base| {
        let src = Path::new(exe).parent().unwrap();
        let model = src.join("locked.traypods");
        fs::write(&model, LOCAL).unwrap();
        fs::write(src.join("other.traypods"), LOCAL).unwrap();
        let _lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&model)
            .unwrap();
        let dst = base.join("TrayPods");
        assert!(matches!(
            Files::prepare(exe, dst.to_str().unwrap().into()),
            Err(Error::Models)
        ));
        assert!(!dst.exists());
    });
}

#[test]
fn only_a_short_local_path_can_come_back_from_the_picker() {
    assert_eq!(super::selection(Some(vec![0])), Ok(None));
    for bad in [
        vec![],
        vec![0xff],
        vec![b'z'; 1041],
        b"relative".to_vec(),
        b"X:\\a\0b".to_vec(),
        br"\\server\x".to_vec(),
    ] {
        assert!(super::selection(Some(bad)).is_err());
    }
    assert!(super::selection(None).is_err());
    assert_eq!(
        super::helper(&["--choose-folder".into(), r"C:\Anything".into()]),
        None
    );
    sample(|_, path| {
        let value = path.to_str().unwrap();
        assert_eq!(
            super::selection(Some(value.as_bytes().to_vec())).unwrap(),
            Some(value.into())
        );
    });
}

#[test]
fn a_fresh_single_file_copy_does_not_create_default_settings() {
    sample(|exe, base| {
        let dst = base.join("TrayPods");
        let mut files = Files::prepare(exe, dst.to_str().unwrap().into()).unwrap();
        files.commit();
        drop(files);
        assert_eq!(fs::read_dir(&dst).unwrap().count(), 1);
        assert!(dst.join("TrayPods.exe").is_file());
    });
}

#[cfg(not(feature = "models-local"))]
mod first_launch {
    use super::*;
    use crate::{
        location::first,
        prefs::{self, Settings},
    };

    #[test]
    fn only_a_fresh_manual_launch_can_request_setup() {
        for arg in [
            "--tray",
            "--live",
            "--demo",
            "--stop",
            "--observe",
            "--choose-folder",
            "--updated",
            "--installed",
            "--relocated",
        ] {
            assert!(first::needed(&[arg.into()]).is_none());
        }
        sample(|exe, _| {
            let folder = Path::new(exe).parent().unwrap();
            assert!(first::fresh(exe));
            fs::create_dir(folder.join("Models")).unwrap();
            fs::write(folder.join("Models/some-other-app.bin"), b"other").unwrap();
            assert!(first::fresh(exe));
            for path in [
                folder.join("Mini2.ini"),
                folder.join(prefs::FILE),
                folder.join("Models/airpods-max-123456.tpmesh"),
                PathBuf::from(format!("{exe}.v0.1.15.42.bak")),
            ] {
                fs::write(&path, b"keep").unwrap();
                assert!(!first::fresh(exe));
                fs::remove_file(path).unwrap();
                assert!(first::fresh(exe));
            }
        });
    }

    #[test]
    fn clean_install_never_imports_sibling_profiles_or_other_downloads() {
        sample(|exe, root| {
            let base = Path::new(exe).parent().unwrap();
            let dest = root.join("Приложения с пробелами 🎧");
            fs::create_dir(&dest).unwrap();
            // These could appear while the window is open.
            for name in [prefs::FILE, "Mini2.ini", "other.exe", "foreign.traypods"] {
                fs::write(base.join(name), b"not ours").unwrap();
            }
            let mut files = Files::install(exe, dest.to_str().unwrap().into()).unwrap();
            assert_eq!(
                files.locked_exe().unwrap().0,
                dest.join("TrayPods.exe").to_str().unwrap()
            );
            files.commit();
            drop(files);
            assert_eq!(fs::read_dir(&dest).unwrap().count(), 2);
            assert_eq!(
                fs::read(dest.join("TrayPods.exe")).unwrap(),
                fs::read(exe).unwrap()
            );
            assert_eq!(
                fs::read_to_string(dest.join(prefs::FILE)).unwrap(),
                Settings::default().encode()
            );
            assert!(!first::fresh(dest.join("TrayPods.exe").to_str().unwrap()));
            assert_eq!(fs::read(base.join(prefs::FILE)).unwrap(), b"not ours");
            assert!(matches!(
                Files::install(exe, dest.to_str().unwrap().into()),
                Err(Error::Occupied)
            ));
        });
    }

    #[test]
    fn cancelled_or_failed_launch_keeps_the_download_and_preexisting_directory() {
        sample(|exe, root| {
            let dest = root.join("TrayPods");
            for exists in [false, true] {
                if exists {
                    fs::create_dir(&dest).unwrap();
                }
                let plan = Files::install(exe, dest.to_str().unwrap().into()).unwrap();
                assert!(dest.join(prefs::FILE).is_file());
                drop(plan);
                assert_eq!(dest.exists(), exists);
                if exists {
                    assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
                }
                assert!(first::fresh(exe));
                assert_eq!(fs::read(exe).unwrap(), b"MZ sample (never executed)");
            }
        });
    }

    #[test]
    fn portable_consent_is_local_and_never_overwrites_saved_settings() {
        sample(|exe, _| {
            let ini = Path::new(exe).with_file_name(prefs::FILE);
            assert!(first::fresh(exe));
            assert!(first::remember_portable(exe));
            assert!(!first::fresh(exe));
            assert_eq!(
                fs::read_to_string(&ini).unwrap(),
                Settings::default().encode()
            );
            fs::write(&ini, b"keep me").unwrap();
            assert!(first::remember_portable(exe));
            assert_eq!(fs::read(&ini).unwrap(), b"keep me");
        });
    }

    #[test]
    fn looking_up_the_default_never_creates_a_directory() {
        let path = crate::location::dialog::suggested(false).unwrap();
        assert!(path.ends_with("\\TrayPods"));
        assert!(crate::location::files::valid(&path));
    }
}
