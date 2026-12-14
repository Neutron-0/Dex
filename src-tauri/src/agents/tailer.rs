//! Incremental Log Tailer
//!
//! Safely reads new lines from log files without loading the full file into memory.
//! Resilient against log rotation, file truncation, encoding errors, and locked files.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Default)]
pub struct LogTailOffset {
    pub last_byte_offset: u64,
    pub last_file_len: u64,
    pub last_mtime: Option<SystemTime>,
}

pub struct LogTailer {
    path: PathBuf,
    offset: LogTailOffset,
    max_bytes_per_read: u64,
}

impl LogTailer {
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            offset: LogTailOffset::default(),
            max_bytes_per_read: 64 * 1024, // 64 KB chunk max per poll
        }
    }

    /// Read newly appended lines since the last poll.
    /// Safely handles file truncation and rotation.
    ///
    /// Only newline-terminated lines are emitted and the offset advances
    /// by exactly the bytes consumed: a trailing partial line (writer
    /// mid-line, or a 64 KB chunk boundary) stays unconsumed and is
    /// re-read whole next poll, instead of being split into two fake
    /// lines (which lost markers straddling the boundary) or skipped.
    pub fn read_new_lines(&mut self) -> std::io::Result<Vec<String>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }

        let metadata = std::fs::metadata(&self.path)?;
        let current_len = metadata.len();
        let current_mtime = metadata.modified().ok();

        // Detect rotation/truncation: shrank below our cursor, or size
        // went backwards from the last observed length.
        if current_len < self.offset.last_byte_offset
            || current_len < self.offset.last_file_len
        {
            self.offset.last_byte_offset = 0;
        }

        if current_len == self.offset.last_byte_offset {
            self.offset.last_file_len = current_len;
            self.offset.last_mtime = current_mtime;
            return Ok(Vec::new());
        }

        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(self.offset.last_byte_offset))?;

        let bytes_to_read = (current_len - self.offset.last_byte_offset).min(self.max_bytes_per_read);
        let mut chunk = Vec::with_capacity(bytes_to_read as usize);
        (&mut file).take(bytes_to_read).read_to_end(&mut chunk)?;
        let bytes_read = chunk.len() as u64;

        // Consume only through the last newline; hold the partial tail.
        let consumed = match chunk.iter().rposition(|&b| b == b'\n') {
            Some(pos) => (pos + 1) as u64,
            None => {
                // No newline at all: either a genuinely partial line at
                // EOF (hold it unconsumed) or a single line longer than
                // the chunk (emit the chunk whole so we cannot wedge).
                if bytes_read >= self.max_bytes_per_read {
                    bytes_read
                } else {
                    0
                }
            }
        };

        let mut lines = Vec::new();
        if consumed > 0 {
            let text = String::from_utf8_lossy(&chunk[..consumed as usize]);
            for line in text.lines() {
                lines.push(line.to_string());
            }
        }

        // Advance by bytes actually consumed (never past the partial tail).
        self.offset.last_byte_offset += consumed;
        self.offset.last_file_len = self.offset.last_byte_offset;
        self.offset.last_mtime = current_mtime;

        Ok(lines)
    }

    pub fn reset(&mut self) {
        self.offset = LogTailOffset::default();
    }

    pub fn get_offset(&self) -> &LogTailOffset {
        &self.offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_log(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dex_tailer_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("agent.log")
    }

    #[test]
    fn partial_line_is_held_until_completed() {
        let path = temp_log("partial");
        std::fs::write(&path, "generat").unwrap();
        let mut tailer = LogTailer::new(&path);
        assert!(tailer.read_new_lines().unwrap().is_empty(), "partial line must be held");
        assert_eq!(tailer.get_offset().last_byte_offset, 0);

        // Writer completes the line split across polls: one whole line.
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(f, "ing response").unwrap();
        let lines = tailer.read_new_lines().unwrap();
        assert_eq!(lines, vec!["generating response".to_string()]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn truncation_resets_and_rereads() {
        let path = temp_log("trunc");
        std::fs::write(&path, "line one\nline two\n").unwrap();
        let mut tailer = LogTailer::new(&path);
        assert_eq!(tailer.read_new_lines().unwrap().len(), 2);
        std::fs::write(&path, "fresh\n").unwrap();
        let lines = tailer.read_new_lines().unwrap();
        assert_eq!(lines, vec!["fresh".to_string()]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
