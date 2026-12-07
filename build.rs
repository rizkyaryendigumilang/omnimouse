use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_msvc_rc() -> Option<PathBuf> {
    if let Ok(status) = Command::new("rc.exe").arg("/?").output() {
        if status.status.success() || !status.stdout.is_empty() || !status.stderr.is_empty() {
            return Some(PathBuf::from("rc.exe"));
        }
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(kits_bin)
        .ok()?
        .filter_map(|e| e.ok().map(|x| x.path().join("x64").join("rc.exe")))
        .filter(|p| p.is_file())
        .collect();
    versions.sort();
    versions.pop()
}

fn main() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    // Link native Windows system libraries for GDI+, DWM dark titlebar, and Process Memory APIs
    println!("cargo:rustc-link-lib=gdiplus");
    println!("cargo:rustc-link-lib=dwmapi");
    println!("cargo:rustc-link-lib=psapi");

    let ico = Path::new("assets").join("omnimouse.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    if !ico.is_file() {
        return;
    }

    let abs_ico = fs::canonicalize(&ico).unwrap_or(ico);
    let ico_str = abs_ico
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "\\\\");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("omnimouse_icon.rc");
    if fs::write(&rc_path, format!("1 ICON \"{ico_str}\"\n")).is_err() {
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        let obj = out_dir.join("omnimouse_icon.o");
        if Command::new("windres")
            .args([rc_path.to_str().unwrap(), "-O", "coff", "-o", obj.to_str().unwrap()])
            .status()
            .is_ok_and(|s| s.success())
        {
            println!("cargo:rustc-link-arg={}", obj.display());
        } else {
            println!("cargo:warning=windres failed; OmniMouse.exe built without embedded icon.");
        }
    } else if target_env == "msvc" {
        let res = out_dir.join("omnimouse_icon.res");
        if let Some(rc_exe) = find_msvc_rc() {
            if Command::new(rc_exe)
                .args(["/nologo", "/fo", res.to_str().unwrap(), rc_path.to_str().unwrap()])
                .status()
                .is_ok_and(|s| s.success())
            {
                println!("cargo:rustc-link-arg={}", res.display());
            } else {
                println!("cargo:warning=rc.exe failed; OmniMouse.exe built without embedded icon.");
            }
        } else {
            println!("cargo:warning=rc.exe not found; OmniMouse.exe built without embedded icon.");
        }
    }
}
