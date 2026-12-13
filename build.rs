//! Build id: changes with the source.
//! Windows: find SDL3.lib, ship SDL3.dll.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Folder holding SDL3.lib and SDL3.dll.
const SDL3_DIR_ENV: &str = "AURELIA_SDL3_DIR";

fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    println!("cargo:rustc-env=AURELIA_INPUT_BUILD={nanos:x}");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    if windows && std::env::var_os("CARGO_FEATURE_SDL").is_some() {
        windows_sdl();
    }
}

/// No pkg-config: point at a prebuilt SDL3.
fn windows_sdl() {
    println!("cargo:rerun-if-env-changed={SDL3_DIR_ENV}");
    let dir = match std::env::var_os(SDL3_DIR_ENV) {
        Some(dir) => PathBuf::from(dir),
        None => {
            // tools/fetch-sdl3.ps1 puts it here.
            let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
                Ok("aarch64") => "arm64",
                Ok("x86") => "x86",
                _ => "x64",
            };
            let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
            Path::new(&manifest).join("vendor/SDL3/lib").join(arch)
        }
    };
    if !dir.join("SDL3.lib").is_file() {
        println!(
            "cargo:warning=SDL3.lib not in {}; run tools/fetch-sdl3.ps1 or set {SDL3_DIR_ENV}",
            dir.display()
        );
        return;
    }
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rerun-if-changed={}", dir.join("SDL3.dll").display());
    // Exes load SDL3.dll from their own folder.
    let Some(out) = std::env::var_os("OUT_DIR") else {
        return;
    };
    // OUT_DIR is target/<profile>/build/<crate>/out.
    let Some(profile) = Path::new(&out).ancestors().nth(3) else {
        return;
    };
    for sub in ["", "deps", "examples"] {
        let target = profile.join(sub);
        if target.is_dir() {
            let _ = std::fs::copy(dir.join("SDL3.dll"), target.join("SDL3.dll"));
        }
    }
}
