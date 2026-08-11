//! Rust Desk Pet — Tauri v2 entry point.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    rust_desk_pet_lib::run();
}
