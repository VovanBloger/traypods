// Small COFF resource object for Windows x64. No SDK, rc.exe or external image
// tools are needed. Icon layers are copied unchanged from the original ICOs.
use std::{collections::BTreeMap, env, fs, path::PathBuf};
type Map = BTreeMap<u32, BTreeMap<u32, Vec<u8>>>;
// Only debug builds include a separate test transport. It accepts fixture
// endpoints and validates the production scripts without a network connection.
fn controller_fixture(base: &str) {
    println!("cargo:rustc-check-cfg=cfg(has_fixture)");
    if env::var("PROFILE").as_deref() != Ok("debug") {
        return;
    }
    for file in [
        "checks/fake_adb.rs",
        "radio/bluetooth.sh",
        "radio/short-buffer.sh",
    ] {
        println!("cargo:rerun-if-changed={base}{file}");
    }
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("fixture adb.exe");
    let status = std::process::Command::new(env::var_os("RUSTC").unwrap())
        .args([
            "--edition=2021",
            "--crate-name",
            "fixture_adb",
            "-Cstrip=symbols",
        ])
        .arg(format!("{base}checks/fake_adb.rs"))
        .arg("-o")
        .arg(path)
        .status()
        .expect("build fixture executable");
    assert!(status.success());
    println!("cargo:rustc-cfg=has_fixture");
}
fn word(b: &mut Vec<u8>, v: u16) {
    b.extend(v.to_le_bytes());
}
fn long(b: &mut Vec<u8>, v: u32) {
    b.extend(v.to_le_bytes());
}
fn wide(b: &mut Vec<u8>, s: &str) {
    for c in s.encode_utf16().chain([0]) {
        word(b, c);
    }
}
fn align(b: &mut Vec<u8>) {
    while b.len() % 4 != 0 {
        b.push(0)
    }
}
fn block(key: &str, len: u16, kind: u16, body: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut b = Vec::new();
    word(&mut b, 0);
    word(&mut b, len);
    word(&mut b, kind);
    wide(&mut b, key);
    align(&mut b);
    body(&mut b);
    let size = b.len() as u16;
    b[..2].copy_from_slice(&size.to_le_bytes());
    align(&mut b);
    b
}
fn version() -> Vec<u8> {
    version_for("TrayPods", "TrayPods · Выбор аудиовыхода")
}
fn version_for(product: &str, description: &str) -> Vec<u8> {
    let (ver, build, file_version) = {
        let major = env!("CARGO_PKG_VERSION_MAJOR").parse::<u16>().unwrap() as u32;
        let minor = env!("CARGO_PKG_VERSION_MINOR").parse::<u16>().unwrap() as u32;
        let patch = env!("CARGO_PKG_VERSION_PATCH").parse::<u16>().unwrap() as u32;
        (
            (major << 16) | minor,
            patch << 16,
            concat!(
                env!("CARGO_PKG_VERSION_MAJOR"),
                ".",
                env!("CARGO_PKG_VERSION_MINOR"),
                ".",
                env!("CARGO_PKG_VERSION_PATCH"),
                ".0"
            ),
        )
    };
    block("VS_VERSION_INFO", 52, 0, |b| {
        for n in [
            0xfeef04bd, 0x10000, ver, build, ver, build, 0x3f, 2, 0x40004, 1, 0, 0, 0,
        ] {
            long(b, n)
        }
        b.extend(block("StringFileInfo", 0, 1, |s| {
            s.extend(block("041904B0", 0, 1, |t| {
                for (k, v) in [
                    ("FileDescription", description),
                    ("FileVersion", file_version),
                    ("ProductName", product),
                    ("ProductVersion", env!("CARGO_PKG_VERSION")),
                    ("InternalName", env!("CARGO_PKG_NAME")),
                ] {
                    t.extend(block(k, (v.encode_utf16().count() + 1) as u16, 1, |b| {
                        wide(b, v)
                    }));
                }
            }))
        }));
        b.extend(block("VarFileInfo", 0, 1, |v| {
            v.extend(block("Translation", 4, 0, |t| {
                word(t, 0x419);
                word(t, 1200)
            }))
        }));
    })
}
fn icon(map: &mut Map, name: &str, group: u32, sizes: &[u8]) {
    let path = format!("../assets/icons/{name}.ico");
    println!("cargo:rerun-if-changed={path}");
    let f = fs::read(path).unwrap();
    let mut g = vec![0, 0, 1, 0];
    word(&mut g, sizes.len() as u16);
    let count = u16::from_le_bytes([f[4], f[5]]) as usize;
    for (i, &size) in sizes.iter().enumerate() {
        let r = f[6..6 + count * 16]
            .as_chunks::<16>().0.iter()
            .find(|r| r[0] == size && r[1] == size)
            .unwrap();
        let n = u32::from_le_bytes(r[8..12].try_into().unwrap()) as usize;
        let start = u32::from_le_bytes(r[12..16].try_into().unwrap()) as usize;
        let id = group * 100 + i as u32;
        g.extend_from_slice(&r[..12]);
        word(&mut g, id as u16);
        map.entry(3)
            .or_default()
            .insert(id, f[start..start + n].to_vec());
    }
    map.entry(14).or_default().insert(group, g);
}
fn dir(b: &mut Vec<u8>, n: usize) {
    b.extend([0; 14]);
    word(b, n as u16);
}
fn emit(map: Map) {
    let items = map.values().map(|d| d.len()).sum::<usize>();
    let mut data = Vec::new();
    let root = 16 + 8 * map.len();
    let lang = root + 16 * map.len() + items * 8;
    let infos = lang + items * 24;
    let payload = infos + items * 16;
    dir(&mut data, map.len());
    let mut off = root;
    let branch = 0x80000000;
    for (typ, ids) in &map {
        long(&mut data, *typ);
        long(&mut data, branch | off as u32);
        off += 16 + ids.len() * 8;
    }
    for ids in map.values() {
        dir(&mut data, ids.len());
        for id in ids.keys() {
            long(&mut data, *id);
            long(&mut data, branch | off as u32);
            off += 24;
        }
    }
    for i in 0..items {
        dir(&mut data, 1);
        long(&mut data, 0);
        long(&mut data, (infos + i * 16) as u32)
    }
    let mut body = Vec::new();
    let mut rel = Vec::new();
    for r in map.values().flat_map(|e| e.values()) {
        long(&mut rel, data.len() as u32);
        long(&mut rel, 0);
        word(&mut rel, 3); // IMAGE_REL_AMD64_ADDR32NB
        long(&mut data, (payload + body.len()) as u32);
        long(&mut data, r.len() as u32);
        long(&mut data, 0);
        long(&mut data, 0);
        body.extend_from_slice(r);
        align(&mut body);
    }
    assert_eq!(data.len(), payload);
    data.extend(body);
    let mut b = Vec::new();
    word(&mut b, 0x8664);
    word(&mut b, 1);
    long(&mut b, 0);
    long(&mut b, (60 + data.len() + rel.len()) as u32);
    long(&mut b, 1);
    long(&mut b, 0);
    b.extend(b".rsrc\0\0\0");
    b.extend([0; 8]);
    long(&mut b, data.len() as u32);
    long(&mut b, 60);
    long(&mut b, (60 + data.len()) as u32);
    long(&mut b, 0);
    word(&mut b, items as u16);
    word(&mut b, 0);
    long(&mut b, 0x40300040);
    b.extend(data);
    b.extend(rel);
    b.extend(b".rsrc\0\0\0");
    long(&mut b, 0);
    word(&mut b, 1);
    word(&mut b, 0);
    b.extend([3, 0]);
    long(&mut b, 4);
    let obj = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("traypods-res.obj");
    fs::write(&obj, b).unwrap();
    println!("cargo:rustc-link-arg={}", obj.display());
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        // Identical source and resources must give a verifiable, stable PE.
        let direct = env::var("CARGO_ENCODED_RUSTFLAGS")
            .is_ok_and(|flags| flags.split('\x1f').any(|arg| arg == "linker-flavor=ld"));
        let prefix = if direct { "" } else { "-Wl," };
        println!("cargo:rustc-link-arg={prefix}--no-insert-timestamp");
    }
}
