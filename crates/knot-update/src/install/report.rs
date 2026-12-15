//! The replace helper's outcome, left in Knot's data folder for the next
//! launch to read, log and, on failure, show (D6 step 6).
//!
//! The report is the only record of a failed install, so losing it must not
//! look like "no update was tried". It's written atomically (a temp file in
//! the same folder, then a rename), and [`Report::take`] tells a missing
//! report apart from one it couldn't read.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use semver::Version;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::consts::{UPDATE_RESULT_FILE, UPDATE_RESULT_TEMP_FILE};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// The version the helper tried to install.
    pub version: Version,
    /// Why it didn't, or `None` if it did.
    pub error:   Option<String>,
}

/// A report was left but can't be used: the last update didn't finish, or
/// its outcome was lost.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum UnreadableReport {
    /// The report file exists but couldn't be read.
    #[error("couldn't read the update report: {0}")]
    Read(#[source] io::Error),

    /// The report file isn't a report: truncated, or from an older format.
    #[error("the update report is corrupt: {0}")]
    Corrupt(#[source] serde_json::Error),

    /// Only the temp file is there: the helper stopped while writing.
    #[error("the update report was never finished")]
    Interrupted,
}

impl Report {
    /// Writes the report into `data_dir`, replacing any earlier one. The
    /// report appears whole or not at all.
    ///
    /// # Errors
    ///
    /// If the folder can't be written.
    pub fn write(&self, data_dir: &Path) -> io::Result<()> {
        self.write_with(data_dir, Write::write_all)
    }

    /// [`Report::write`], with the byte write supplied so tests can fail it
    /// halfway.
    fn write_with(&self, data_dir: &Path, write: impl FnOnce(&mut File, &[u8]) -> io::Result<()>)
                  -> io::Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let temp = data_dir.join(UPDATE_RESULT_TEMP_FILE);
        let written = File::create(&temp).and_then(|mut file| {
                                             write(&mut file, &json)?;
                                             file.sync_all()
                                         })
                                         .and_then(|()| {
                                             std::fs::rename(&temp,
                                                             data_dir.join(UPDATE_RESULT_FILE))
                                         });
        if written.is_err() {
            // Best effort: a temp file left behind is read as `Interrupted`.
            drop(std::fs::remove_file(&temp));
        }
        written
    }

    /// Reads and removes the report in `data_dir`, so it's reported once.
    ///
    /// `None` if no update left one. `Some(Err(_))` if one was left but
    /// can't be used; it's removed too.
    #[must_use]
    pub fn take(data_dir: &Path) -> Option<Result<Self, UnreadableReport>> {
        let path = data_dir.join(UPDATE_RESULT_FILE);
        let temp = data_dir.join(UPDATE_RESULT_TEMP_FILE);
        let interrupted = std::fs::remove_file(&temp).is_ok();
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return interrupted.then_some(Err(UnreadableReport::Interrupted));
            }
            Err(error) => {
                drop(std::fs::remove_file(&path));
                return Some(Err(UnreadableReport::Read(error)));
            }
        };
        drop(std::fs::remove_file(&path));
        Some(serde_json::from_slice(&bytes).map_err(UnreadableReport::Corrupt))
    }
}

#[cfg(test)]
mod tests;
