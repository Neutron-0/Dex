use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let vosk_lib_dir = PathBuf::from(&manifest_dir).join("lib").join("vosk");

    println!("cargo:rustc-link-search=native={}", vosk_lib_dir.display());
    println!("cargo:rerun-if-changed=lib/vosk");

    // Copy runtime DLLs to OUT_DIR and target directory
    if let Ok(out_dir) = env::var("OUT_DIR") {
        let target_dir = PathBuf::from(out_dir)
            .ancestors()
            .nth(3)
            .map(|p| p.to_path_buf());

        if let Some(target) = target_dir {
            let deps_dir = target.join("deps");
            if let Ok(entries) = fs::read_dir(&vosk_lib_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("dll") {
                        let filename = path.file_name().unwrap();
                        let _ = fs::copy(&path, target.join(filename));
                        let _ = fs::copy(&path, deps_dir.join(filename));
                    }
                }
            }
        }
    }

    // Static VC runtime: no VC++ redistributable prerequisite on end-user
    // machines (the deprecated STATIC_VCRUNTIME env mechanism warned on
    // every build; this is its supported replacement in tauri-build 2.8).
    let attrs = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new().static_vc_runtime(true));
    tauri_build::try_build(attrs).expect("failed to run tauri-build");
}
