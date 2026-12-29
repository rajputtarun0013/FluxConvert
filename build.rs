use std::{env, fs, path::PathBuf, process::Command};

// Rasterize the same three ribbons used in the application header.
fn pixel(x: f32, y: f32) -> [u8; 4] {
    let dx = (x - 18.).abs() - 10.;
    let dy = (y - 18.).abs() - 10.;
    if dx.max(0.).hypot(dy.max(0.)) > 8. {
        return [0; 4];
    }
    let x = (x - 4.) * 36. / 28.;
    let y = (y - 4.) * 36. / 28.;
    let p = x + 0.625 * y;
    if (3.0..11.).contains(&y) && (11.875..37.875).contains(&p) {
        [173, 157, 255, 255]
    } else if (15.0..23.).contains(&y) && (14.375..37.375).contains(&p) {
        [136, 105, 248, 255]
    } else if (23.0..34.).contains(&y) && (24.375..34.375).contains(&p) {
        [94, 218, 182, 255]
    } else {
        [23, 26, 34, 255]
    }
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut ico = vec![0, 0, 1, 0, 4, 0];
    let mut data = Vec::new();
    for n in [16u32, 32, 64, 128] {
        let mut pixels = Vec::new();
        for y in 0..n {
            for x in 0..n {
                let mut sum = [0u32; 4];
                for i in 0..4 {
                    for j in 0..4 {
                        let p = pixel(
                            (x as f32 + (i as f32 + 0.5) / 4.) * 36. / n as f32,
                            (y as f32 + (j as f32 + 0.5) / 4.) * 36. / n as f32,
                        );
                        for k in 0..4 {
                            sum[k] += p[k] as u32;
                        }
                    }
                }
                pixels.extend(sum.map(|v| (v / 16) as u8));
            }
        }
        if n == 64 {
            fs::write(out.join("brand.rgba"), &pixels).unwrap()
        }
        let mask = n.div_ceil(32) * 4 * n;
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((40 + n * n * 4 + mask).to_le_bytes());
        ico.extend((70 + data.len() as u32).to_le_bytes());
        for v in [40, n, 2 * n, 1 + (32 << 16), 0, n * n * 4, 0, 0, 0, 0] {
            data.extend(v.to_le_bytes())
        }
        for row in pixels.chunks(n as usize * 4).rev() {
            for p in row.chunks(4) {
                data.extend([p[2], p[1], p[0], p[3]]);
            }
        }
        data.resize(data.len() + mask as usize, 0);
    }
    ico.extend(data);
    fs::write(out.join("app.ico"), ico).unwrap();
    fs::write(out.join("app.rc"), "1 ICON \"app.ico\"\n").unwrap();
    if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu" {
        let status = Command::new("windres")
            .args(["app.rc", "-O", "coff", "-o", "app.res"])
            .current_dir(&out)
            .status()
            .unwrap();
        assert!(status.success());
        println!("cargo:rustc-link-arg={}", out.join("app.res").display());
    }
}
