use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/perflite_cat.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = match env::var("CARGO_MANIFEST_DIR") {
        Ok(d) => PathBuf::from(d),
        Err(_) => return,
    };
    let ico_path = manifest_dir.join("assets").join("perflite_cat.ico");
    if !ico_path.is_file() {
        return;
    }

    let out_dir = match env::var("OUT_DIR") {
        Ok(d) => PathBuf::from(d),
        Err(_) => return,
    };

    // Use a relative icon reference with -I <assets_dir> so no local absolute path enters resources.
    let rc_path = out_dir.join("perflite_icon.rc");
    if fs::write(&rc_path, "1 ICON \"perflite_cat.ico\"\n").is_err() {
        return;
    }
    let assets_dir = manifest_dir.join("assets");
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "gnu" {
        let obj_path = out_dir.join("perflite_icon.o");
        for tool in ["windres", "x86_64-w64-mingw32-windres"] {
            if let Ok(status) = Command::new(tool)
                .arg("-I")
                .arg(&assets_dir)
                .arg("-i")
                .arg(&rc_path)
                .arg("-o")
                .arg(&obj_path)
                .arg("-O")
                .arg("coff")
                .status()
            {
                if status.success() && obj_path.is_file() {
                    println!("cargo:rustc-link-arg-bin=perflite-rs={}", obj_path.display());
                    return;
                }
            }
        }
    } else if target_env == "msvc" {
        let res_path = out_dir.join("perflite_icon.res");
        if let Ok(status) = Command::new("rc.exe")
            .arg("/nologo")
            .arg("/I")
            .arg(&assets_dir)
            .arg("/fo")
            .arg(&res_path)
            .arg(&rc_path)
            .status()
        {
            if status.success() && res_path.is_file() {
                println!("cargo:rustc-link-arg-bin=perflite-rs={}", res_path.display());
            }
        }
    }
}
