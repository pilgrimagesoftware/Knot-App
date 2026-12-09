//! The application log file, rotated when it reaches its size cap.
//!
//! The log is one file per run plus the previous run's. Within a run it was
//! unbounded: every adapter's and server's stderr lands here. Past
//! [`APP_LOG_MAX_BYTES`] the current file is moved to the previous one's name
//! and a fresh one is started, the same step a new run takes.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

use crate::consts::{APP_LOG_FILE_NAME, APP_LOG_PREVIOUS_FILE_NAME};

/// The log file, which rotates itself once it holds `max` bytes.
pub(crate) struct RotatingLog {
    directory: PathBuf,
    file:      File,
    written:   u64,
    max:       u64,
}

impl RotatingLog {
    /// `file` is the current log in `directory`, holding nothing yet.
    pub(crate) fn new(directory: PathBuf, file: File, max: u64) -> Self {
        Self { directory,
               file,
               written: 0,
               max }
    }

    /// Moves the current file aside and starts an empty one. A failure keeps
    /// writing to the old file: losing the log's bound is better than
    /// losing the log.
    fn rotate(&mut self) {
        let current = self.directory.join(APP_LOG_FILE_NAME);
        if std::fs::rename(&current, self.directory.join(APP_LOG_PREVIOUS_FILE_NAME)).is_ok()
           && let Ok(file) = File::create(&current)
        {
            self.file = file;
        }
        self.written = 0;
    }
}

impl Write for RotatingLog {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let incoming = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if self.written > 0 && self.written.saturating_add(incoming) > self.max {
            self.rotate();
        }
        let written = self.file.write(bytes)?;
        self.written = self.written
                           .saturating_add(u64::try_from(written).unwrap_or(u64::MAX));
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::RotatingLog;
    use crate::consts::{APP_LOG_FILE_NAME, APP_LOG_PREVIOUS_FILE_NAME};

    /// Past its cap the log moves aside and a new one starts, so neither file
    /// grows past the cap plus one write.
    #[test]
    fn the_log_rotates_at_its_cap() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let current = dir.path().join(APP_LOG_FILE_NAME);
        let file = std::fs::File::create(&current).expect("the log");
        let mut log = RotatingLog::new(dir.path().to_path_buf(), file, 10);

        log.write_all(b"aaaaaaaa\n").expect("written");
        log.write_all(b"bbbbbbbb\n").expect("written");

        let previous = std::fs::read_to_string(dir.path().join(APP_LOG_PREVIOUS_FILE_NAME))
            .expect("the rotated log");
        assert_eq!(previous, "aaaaaaaa\n");
        assert_eq!(std::fs::read_to_string(&current).expect("the new log"),
                   "bbbbbbbb\n");
    }
}
