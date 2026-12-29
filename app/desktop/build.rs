// Resource generation runs on the build host, never at user logon.
#![allow(dead_code)]
include!("../checks/resources.rs");
fn main() {
    println!("cargo:rerun-if-changed=assets/TrayPods.manifest");
    println!("cargo:rerun-if-changed=../checks/resources.rs");
    println!("cargo:rerun-if-changed=../THIRD-PARTY-NOTICES.txt");
    let mut map = Map::new();
    let sizes = [16i32, 24, 32, 48];
    let mut group = vec![0, 0, 1, 0];
    word(&mut group, sizes.len() as u16);
    for &n in &sizes {
        let mut d = vec![];
        for x in [40, n, n * 2, 0x200001, 0, n * n * 4, 0, 0, 0, 0] {
            long(&mut d, x as u32)
        }
        for y in (0..n).rev() {
            for x in 0..n {
                let mut v = [0u32; 4];
                for i in 0..16 {
                    let x = (x as f32 + (i % 4) as f32 * 0.25 + 0.125) * 32. / n as f32 - 16.;
                    let y = (y as f32 + (i / 4) as f32 * 0.25 + 0.125) * 32. / n as f32 - 16.;
                    let dist = (x.abs() - 8.6).max(0.).powi(2) + (y.abs() - 8.6).max(0.).powi(2);
                    if dist > 46. {
                        continue;
                    }
                    let light = if [-9., -4.5, 0., 4.5, 9.]
                        .iter()
                        .zip([2.6, 6., 9., 5., 2.8])
                        .any(|(&a, h)| {
                            (x - a).powi(2) + (y.abs() - h + 1.35).max(0.).powi(2) < 1.88
                        }) {
                        [255, 253, 250, 255]
                    } else {
                        [
                            (232. - y) as u32,
                            (91. - y * 1.9) as u32,
                            (116. - x) as u32,
                            255,
                        ]
                    };
                    for (q, r) in v.iter_mut().zip(light) {
                        *q += r
                    }
                }
                if v[3] == 0 {
                    d.extend([0; 4])
                } else {
                    for t in &v[..3] {
                        d.push((t * 255 / v[3]) as u8)
                    }
                    d.push((v[3] / 16) as u8)
                }
            }
        }
        d.resize(d.len() + ((n as usize + 31) / 32) * 4 * n as usize, 0);
        group.extend([n as u8, n as u8, 0, 0]);
        word(&mut group, 1);
        word(&mut group, 32);
        long(&mut group, d.len() as u32);
        word(&mut group, n as u16);
        map.entry(3).or_default().insert(n as u32, d);
    }
    map.entry(14).or_default().insert(1, group);
    icon(&mut map, "Mini2", 2, &[24]);
    icon(&mut map, "Vault-White", 3, &[24]);
    icon(&mut map, "Station-Max-Midnight", 4, &[24]);
    map.entry(16).or_default().insert(1, version());
    map.entry(24)
        .or_default()
        .insert(1, include_bytes!("assets/TrayPods.manifest").to_vec());
    // Include the dependency license even in the single-file distribution.
    map.entry(10)
        .or_default()
        .insert(1, include_bytes!("../THIRD-PARTY-NOTICES.txt").to_vec());
    emit(map);
}
