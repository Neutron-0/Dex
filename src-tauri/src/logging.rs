//! Durable, rotating local logs and crash reports.
//!
//! Dex is a desktop app: when something goes wrong on a user's machine there
//! is no server to ask. Every run writes to `%APPDATA%\Dex\logs\dex.log`
//! (5 MB cap, 5 files kept) and panics additionally produce a standalone
//! `crash-<timestamp>.log` with a captured backtrace so a user can attach it
//! to a bug report.
//!
//! Deliberately dependency-light: one file, one mutex, no network. Logging
//! must never be able to take the app down, so every IO error is ignored.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
const KEEP_FILES: usize = 5;

struct FileLogger {
    file: Mutex<File>,
}

impl log::Log for FileLogger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} [{:<5}] {}: {}\n",
            chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z"),
            record.level(),
            record.target(),
            record.args()
        );
        if let Ok(mut file) = self.file.lock() {
            let _ = file.write_all(line.as_bytes());
            let _ = file.flush();
        }
    }

    fn flush(&self) {
        if let Ok(mut file) = self.file.lock() {
            let _ = file.flush();
        }
    }
}

static LOGGER: OnceLock<FileLogger> = OnceLock::new();

/// `%APPDATA%\Dex\logs` (falls back to the working directory).
pub fn log_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Dex")
        .join("logs")
}

pub fn log_file() -> PathBuf {
    log_dir().join("dex.log")
}

/// Rotate `dex.log` to `dex.log.1` ... `dex.log.4` when it exceeds the cap.
fn rotate_if_needed(path: &Path) {
    let too_big = fs::metadata(path)
        .map(|m| m.len() >= MAX_LOG_BYTES)
        .unwrap_or(false);
    if !too_big {
        return;
    }
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let _ = fs::remove_file(dir.join(format!("dex.log.{KEEP_FILES}")));
    for index in (1..KEEP_FILES).rev() {
        let from = dir.join(format!("dex.log.{index}"));
        let to = dir.join(format!("dex.log.{}", index + 1));
        if from.exists() {
            let _ = fs::rename(from, to);
        }
    }
    let _ = fs::rename(path, dir.join("dex.log.1"));
}

/// Install the rotating logger and the crash-report panic hook.
/// Returns the active log file path (also logged once initialized).
pub fn init() -> PathBuf {
    let dir = log_dir();
    let path = log_file();
    let _ = fs::create_dir_all(&dir);
    rotate_if_needed(&path);

    if let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) {
        let logger = LOGGER.get_or_init(|| FileLogger {
            file: Mutex::new(file),
        });
        // `set_logger` can only fail if another logger was installed first
        // (tests, host embedding); the file logger still works via direct use.
        let _ = log::set_logger(logger);
        log::set_max_level(log::LevelFilter::Info);
    }

    install_panic_hook(dir);
    path
}

fn install_panic_hook(dir: PathBuf) {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let now = chrono::Local::now();
        let message = if let Some(text) = info.payload().downcast_ref::<&str>() {
            (*text).to_string()
        } else if let Some(text) = info.payload().downcast_ref::<String>() {
            text.clone()
        } else {
            "non-string panic payload".to_string()
        };
        let location = info
            .location()
            .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let backtrace = std::backtrace::Backtrace::force_capture();
        let report = format!(
            "Dex crash report\n\
             version: {}\n\
             time: {}\n\
             os: {} {}\n\
             location: {}\n\
             message: {}\n\n\
             backtrace (symbols need a debug build / pdb):\n{}\n",
            env!("CARGO_PKG_VERSION"),
            now.to_rfc3339(),
            std::env::consts::OS,
            std::env::consts::ARCH,
            location,
            message,
            backtrace
        );
        let crash_path = dir.join(format!("crash-{}.log", now.format("%Y%m%d-%H%M%S")));
        let _ = fs::write(&crash_path, &report);
        log::error!(
            target: "crash",
            "panic at {}: {} (report: {})",
            location,
            message,
            crash_path.display()
        );
        default_hook(info);
    }));
}

/// Convenience for call sites that want a durable line without pulling in
/// the `log` macros.
pub fn record(level: log::Level, target: &str, message: &str) {
    log::log!(target: target, level, "{}", message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_creates_numbered_backups_and_fresh_file() {
        let dir = std::env::temp_dir().join(format!("dex-log-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("dex.log");
        fs::write(&path, vec![b'x'; (MAX_LOG_BYTES as usize) + 1]).unwrap();

        rotate_if_needed(&path);

        assert!(!path.exists(), "oversized log must be rotated away");
        assert!(dir.join("dex.log.1").exists(), "backup must exist");
        let _ = fs::remove_dir_all(&dir);
    }
}
