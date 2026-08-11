//! Minimal file logger (P2-2).
//!
//! The app runs with `windows_subsystem = "windows"`, so no console exists to
//! read `eprintln` output on a user machine. This module appends timestamped
//! lines to `<config>/dex-pet/dex-pet.log` and still echoes to stderr when a
//! console is attached (dev runs). Best-effort: a full disk or missing dir
//! simply means nothing is written — the app never fails because of logging.

use std::fs::OpenOptions;
use std::io::Write;

/// Append a timestamped line to the log file, and echo it to stderr.
pub fn log(msg: &str) {
    let line = format!("{}  {msg}", timestamp());
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())
    {
        let _ = writeln!(f, "{line}");
    }
    eprintln!("{line}");
}

/// Log path: `<config>/dex-pet/dex-pet.log` (same dir as settings/history).
fn log_path() -> std::path::PathBuf {
    let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
    base.join("dex-pet").join("dex-pet.log")
}

/// UTC clock as HH:MM:SS (no chrono dependency needed for a debug log).
fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}
