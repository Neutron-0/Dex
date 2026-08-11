//! Build script: wires up the prebuilt Vosk speech library.
//!
//! The `vosk`/`vosk-sys` crates only ship FFI bindings — the actual C++
//! library must be provided by the project. The prebuilt Windows binaries
//! (import lib + DLLs) live in `lib/vosk/` (from the official
//! `vosk-win64-0.3.45.zip` release of alphacep/vosk-api).
//!
//! This script:
//!   1. Tells the linker where to find `libvosk.lib`.
//!   2. Copies the runtime DLLs (`libvosk.dll` + MinGW runtime) next to the
//!      built executable so it runs without extra PATH setup.

use std::env;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let vosk_dir = manifest.join("lib").join("vosk");

    if !cfg!(target_os = "windows") {
        // Non-Windows builds need their own vosk setup; nothing to do here.
        println!("cargo:rerun-if-changed=build.rs");
        return;
    }

    if !vosk_dir.join("libvosk.lib").exists() {
        panic!(
            "vosk library missing: expected {} — download vosk-win64-0.3.45.zip \
             from alphacep/vosk-api releases and extract libvosk.lib + the DLLs into lib/vosk/",
            vosk_dir.display()
        );
    }

    // 1) Let the linker find the import library.
    println!("cargo:rustc-link-search=native={}", vosk_dir.display());

    // 2) Copy runtime DLLs next to the produced executable.
    let target_dir = match env::var("CARGO_TARGET_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => manifest.join("target"),
    };
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let out_dir = target_dir.join(&profile);

    let dlls = [
        "libvosk.dll",
        "libstdc++-6.dll",
        "libgcc_s_seh-1.dll",
        "libwinpthread-1.dll",
    ];
    for dll in dlls {
        let src = vosk_dir.join(dll);
        let dst = out_dir.join(dll);
        if src.exists() && (!dst.exists() || !files_equal(&src, &dst)) {
            let _ = std::fs::copy(&src, &dst);
        }
    }

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", vosk_dir.display());
}

fn files_equal(a: &Path, b: &Path) -> bool {
    std::fs::metadata(a).ok().map(|m| m.len()) == std::fs::metadata(b).ok().map(|m| m.len())
}
