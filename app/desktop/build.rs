// Resource generation runs on the build host, never at user logon.
#![allow(dead_code)]
include!("../checks/resources.rs");
fn main() {
    #[cfg(feature = "mini2")]
    controller_fixture("../");
    println!("cargo:rerun-if-changed=assets/TrayPods.manifest");
    println!("cargo:rerun-if-changed=../checks/resources.rs");
    println!("cargo:rerun-if-changed=../THIRD-PARTY-NOTICES.txt");
    let mut map = Map::new();
    icon(&mut map, "TrayPods", 1, &[16, 24, 32, 48]);
    icon(&mut map, "Mini2", 2, &[24]);
    icon(&mut map, "Vault-White", 3, &[24]);
    icon(&mut map, "Station-Max-Midnight", 4, &[24]);
    map.entry(16).or_default().insert(1, version());
    map.entry(24).or_default().insert(
        1,
        include_str!("assets/TrayPods.manifest")
            .replace("0.0.0.0", concat!(env!("CARGO_PKG_VERSION"), ".0"))
            .into_bytes(),
    );
    // Include the dependency license even in the single-file distribution.
    map.entry(10)
        .or_default()
        .insert(1, include_bytes!("../THIRD-PARTY-NOTICES.txt").to_vec());
    emit(map);
}
