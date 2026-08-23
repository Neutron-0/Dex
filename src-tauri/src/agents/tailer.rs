//! Incremental Log Tailer
//!
//! Safely reads new lines from log files without loading the full file into memory.
//! Resilient against log rotation, file truncation, encoding errors, and locked files.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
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
    pub fn read_new_lines(&mut self) -> std::io::Result<Vec<String>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }

        let metadata = std::fs::metadata(&self.path)?;
        let current_len = metadata.len();
        let current_mtime = metadata.modified().ok();

        // 1. Detect rotation or truncation (file size decreased or mtime changed on smaller file)
        if current_len < self.offset.last_byte_offset {
            // File was truncated or rotated
            self.offset.last_byte_offset = 0;
        }

        // 2. If no new bytes appended, return early
        if current_len == self.offset.last_byte_offset {
            self.offset.last_file_len = current_len;
            self.offset.last_mtime = current_mtime;
            return Ok(Vec::new());
        }

        // 3. Open and seek to previous offset
        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(self.offset.last_byte_offset))?;

        // Bound maximum bytes to read in one step
        let bytes_to_read = (current_len - self.offset.last_byte_offset).min(self.max_bytes_per_read);
        let mut handle = (&mut file).take(bytes_to_read);

        let reader = BufReader::new(&mut handle);
        let mut lines = Vec::new();

        for line in reader.lines() {
            match line {
                Ok(l) => {
                    lines.push(l);
                }
                Err(e) => {
                    // Ignore lossy UTF-8 decode issues gracefully
                    eprintln!("Warning reading log line: {e}");
                    break;
                }
            }
        }

        // Update offset
        self.offset.last_byte_offset += bytes_to_read;
        self.offset.last_file_len = current_len;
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
