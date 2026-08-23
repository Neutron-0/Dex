use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let vosk_lib = manifest_dir.join("lib").join("vosk");
    println!("cargo:rustc-link-search=native={}", vosk_lib.display());

    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let mut res = winres::WindowsResource::new();
        res.set("FileDescription", "Dex - Native AI Desktop Companion");
        res.set("ProductName", "Dex Pet");
        res.set("OriginalFilename", "dex-pet.exe");
        res.set("LegalCopyright", "Copyright (c) 2026 Dex Contributors");
        let _ = res.compile();
    }
}
