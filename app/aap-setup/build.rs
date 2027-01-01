//! The shipped EXE has only one bounded, compressed, immutable payload.
//! No file collection, path discovery or network requests on a user's PC.
#![allow(dead_code)]
include!("../checks/resources.rs");
#[path = "src/digest.rs"]
mod digest;
#[path = "../locales/compile.rs"]
mod localized;
use digest::sha;
use windows_sys::Win32::Storage::Compression::*;

fn compress(data: &[u8]) -> Vec<u8> {
    let mut output = vec![0u8; data.len() * 2 + 16384];
    let mut size = 0;
    let mut handle = std::ptr::null_mut();
    unsafe {
        assert_ne!(
            CreateCompressor(COMPRESS_ALGORITHM_LZMS, std::ptr::null(), &mut handle),
            0
        );
        let result = Compress(
            handle,
            data.as_ptr().cast(),
            data.len(),
            output.as_mut_ptr().cast(),
            output.len(),
            &mut size,
        );
        CloseCompressor(handle);
        assert_ne!(result, 0);
    }
    output.truncate(size);
    output
}
fn main() {
    localized::generate(localized::Target::AirPods);
    let bench = env::var_os("CARGO_FEATURE_BENCH").is_some();
    let native = env::var_os("CARGO_FEATURE_WINDOWS_SETUP").is_some();
    let bundle = env::var_os("CARGO_FEATURE_BUNDLE").is_some();
    assert!(bench ^ native, "choose either bench or windows-setup");
    assert!(bench || bundle);
    println!("cargo:rerun-if-env-changed=TRAYPODS_AAP_PAYLOAD");
    for path in [
        "../checks/resources.rs",
        "src/digest.rs",
        "usbip-win2.sha256",
        "Setup.manifest",
        "USBIP-LICENSE.txt",
        "../LICENSE",
        "../THIRD-PARTY-NOTICES.txt",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let base = if bundle {
        let dir =
            PathBuf::from(env::var_os("TRAYPODS_AAP_PAYLOAD").expect("run tools/prepare.py first"));
        assert!(dir.is_absolute() && dir.is_dir());
        Some(dir)
    } else {
        None
    };
    let mut raw = Vec::new();
    let mut files = String::new();
    let mut rows: Vec<_> = include_str!("usbip-win2.sha256").lines().collect();
    assert_eq!(rows.len(), 6);
    rows.push("service 0 TrayPods-Aap-Host.exe");
    for (i, line) in rows.iter().enumerate() {
        let cols: Vec<_> = line.split_ascii_whitespace().collect();
        let name = cols[2];
        assert!(name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c)));
        let data = if let Some(dir) = &base {
            let path = dir.join(format!("{name}.part"));
            println!("cargo:rerun-if-changed={}", path.display());
            let data = fs::read(path).expect("missing approved package input");
            if i == 6 {
                assert!((60_001..=524_288).contains(&data.len()) && data.starts_with(b"MZ"));
                for mark in [
                    "StartServiceCtrlDispatcherW",
                    "WinUsb_Initialize",
                    "DiInstallDevice",
                    "TP-AAP-1",
                ] {
                    assert!(
                        data.windows(mark.len()).any(|w| w == mark.as_bytes()),
                        "unexpected service image"
                    );
                }
            } else {
                assert_eq!(data.len(), cols[1].parse::<usize>().unwrap());
                let hash = sha(&data)
                    .unwrap()
                    .iter()
                    .map(|v| format!("{v:02x}"))
                    .collect::<String>();
                assert_eq!(hash, cols[0], "changed original {name}");
            }
            data
        } else {
            format!("synthetic-only-fixture-{i}\n").into_bytes()
        };
        let start = raw.len();
        raw.extend_from_slice(&data);
        files.push_str(&format!(
            "Part{{name:{name:?},start:{start},end:{},hash:{:?}}},\n",
            raw.len(),
            sha(&data).unwrap()
        ));
    }
    let packed = compress(&raw);
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("bundle.bin"), &packed).unwrap();
    fs::write(out.join("parts.rs"),format!(
        "pub const PARTS:[Part;7]=[{files}];\npub const LEN:usize={};\npub const SEAL:Digest={:?};\n",
        raw.len(),sha(&packed).unwrap())).unwrap();
    let mut map = Map::new();
    icon(&mut map, "TrayPods", 1, &[16, 24, 32, 48]);
    let description = if bench {
        "TrayPods · Стенд установки AirPods"
    } else {
        "TrayPods · Модуль AirPods для испытательного ПК"
    };
    map.entry(16)
        .or_default()
        .insert(1, version_for("TrayPods AirPods", description));
    map.entry(24).or_default().insert(
        1,
        include_str!("Setup.manifest")
            .replace("0.0.0.0", concat!(env!("CARGO_PKG_VERSION"), ".0"))
            .into_bytes(),
    );
    let notices = concat!(
        include_str!("../LICENSE"),
        "\n",
        include_str!("../THIRD-PARTY-NOTICES.txt"),
        "\nusbip-win2 0.9.8.1\nhttps://github.com/vadimgrn/usbip-win2\n",
        include_str!("USBIP-LICENSE.txt")
    );
    map.entry(10)
        .or_default()
        .insert(1, notices.as_bytes().to_vec());
    emit(map);
}
