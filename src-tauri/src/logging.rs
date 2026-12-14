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
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
const KEEP_FILES: usize = 5;

struct LoggerState {
    file: File,
    path: PathBuf,
    bytes_written: u64,
    max_bytes: u64,
}

struct FileLogger {
    state: Mutex<LoggerState>,
}

impl FileLogger {
    fn write_line(&self, line: &str) {
        if let Ok(mut state) = self.state.lock() {
            let _ = state.file.write_all(line.as_bytes());
            let _ = state.file.flush();
            state.bytes_written += line.len() as u64;
            if state.bytes_written >= state.max_bytes {
                rotate_and_reopen(&mut state);
            }
        }
    }
}

/// Rotate the active log and reopen a fresh file. Rotation was previously
/// checked only at startup, so a long-running app grew `dex.log` without
/// bound. If the rename fails (e.g. the open handle cannot be moved), fall
/// back to truncating the current file so the cap still holds.
fn rotate_and_reopen(state: &mut LoggerState) {
    let _ = state.file.flush();
    rotate_if_needed(&state.path, state.max_bytes);
    match OpenOptions::new().create(true).append(true).open(&state.path) {
        Ok(new_file) => {
            state.file = new_file;
            state.bytes_written = 0;
        }
        Err(_) => {
            let _ = state.file.set_len(0);
            let _ = state.file.seek(SeekFrom::Start(0));
            state.bytes_written = 0;
        }
    }
    // If the file still exceeds the cap (rename failed but reopening the
    // same path succeeded), truncate via the handle we now hold.
    let still_too_big = fs::metadata(&state.path)
        .map(|m| m.len() >= state.max_bytes)
        .unwrap_or(false);
    if still_too_big {
        let _ = state.file.set_len(0);
        let _ = state.file.seek(SeekFrom::Start(0));
        state.bytes_written = 0;
    }
}

impl log::Log for FileLogger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        // Redact before persisting: error strings can embed tool/provider
        // output (URLs with keys, tokens), and logs are kept on disk and
        // shared in bug reports.
        let raw_line = format!(
            "{} [{:<5}] {}: {}\n",
            chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z"),
            record.level(),
            record.target(),
            record.args()
        );
        let line = crate::privacy::SecretRedactor::redact(&raw_line);
        self.write_line(&line);
    }

    fn flush(&self) {
        if let Ok(mut state) = self.state.lock() {
            let _ = state.file.flush();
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
fn rotate_if_needed(path: &Path, max_bytes: u64) {
    let too_big = fs::metadata(path)
        .map(|m| m.len() >= max_bytes)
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

/// Keep only the newest crash reports (timestamped names sort
/// lexicographically); a crash-looping install otherwise accumulates
/// one file per crash forever.
fn prune_crash_reports(dir: &Path) {
    const KEEP_CRASH_REPORTS: usize = 20;
    let mut reports: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("crash-") && name.ends_with(".log") {
                reports.push(entry.path());
            }
        }
    }
    reports.sort();
    let excess = reports.len().saturating_sub(KEEP_CRASH_REPORTS);
    for stale in reports.into_iter().take(excess) {
        let _ = fs::remove_file(stale);
    }
}

/// Install the rotating logger and the crash-report panic hook.
/// Returns the active log file path (also logged once initialized).
pub fn init() -> PathBuf {
    let dir = log_dir();
    let path = log_file();
    let _ = fs::create_dir_all(&dir);
    prune_crash_reports(&dir);
    rotate_if_needed(&path, MAX_LOG_BYTES);

    if let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) {
        let bytes_written = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let logger = LOGGER.get_or_init(|| FileLogger {
            state: Mutex::new(LoggerState {
                file,
                path: path.clone(),
                bytes_written,
                max_bytes: MAX_LOG_BYTES,
            }),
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
    use log::Log as _;

    #[test]
    fn rotation_creates_numbered_backups_and_fresh_file() {
        let dir = std::env::temp_dir().join(format!("dex-log-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("dex.log");
        fs::write(&path, vec![b'x'; (MAX_LOG_BYTES as usize) + 1]).unwrap();

        rotate_if_needed(&path, MAX_LOG_BYTES);

        assert!(!path.exists(), "oversized log must be rotated away");
        assert!(dir.join("dex.log.1").exists(), "backup must exist");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn runtime_writes_rotate_at_cap_not_just_at_startup() {
        let dir = std::env::temp_dir().join(format!("dex-log-runtime-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("dex.log");
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .expect("open log");
        let logger = FileLogger {
            state: Mutex::new(LoggerState {
                file,
                path: path.clone(),
                bytes_written: 0,
                max_bytes: 64,
            }),
        };

        // 10 lines of ~20 bytes: crosses the 64-byte cap mid-run, when the
        // old implementation never re-checked and grew without bound.
        for _ in 0..10 {
            logger.write_line("01234567890123456789\n");
        }
        logger.flush();

        assert!(
            dir.join("dex.log.1").exists(),
            "mid-run rotation must produce a backup"
        );
        let active_len = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        assert!(
            active_len < 64 + 21,
            "active log must stay near the cap, was {active_len}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
