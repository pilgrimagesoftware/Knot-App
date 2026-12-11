//! The replace helper's outcome, left in Knot's data folder for the next
//! launch to read, log and, on failure, show (D6 step 6).

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::consts::UPDATE_RESULT_FILE;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// The version the helper tried to install.
    pub version: String,
    /// Why it didn't, or `None` if it did.
    pub error:   Option<String>,
}

impl Report {
    /// Writes the report into `data_dir`, replacing any earlier one.
    ///
    /// # Errors
    ///
    /// If the folder can't be written.
    pub fn write(&self, data_dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        std::fs::write(data_dir.join(UPDATE_RESULT_FILE), json)
    }

    /// Reads and removes the report in `data_dir`. `None` if there's none,
    /// or it's unreadable: it's removed either way, so it's reported once.
    #[must_use]
    pub fn take(data_dir: &Path) -> Option<Self> {
        let path = data_dir.join(UPDATE_RESULT_FILE);
        let bytes = std::fs::read(&path).ok()?;
        drop(std::fs::remove_file(&path));
        serde_json::from_slice(&bytes).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_read_once() {
        let dir = tempfile::tempdir().expect("temp dir");
        let report = Report { version: "1.47.0".to_owned(),
                              error:   Some("refused".to_owned()), };
        report.write(dir.path()).expect("write");
        assert_eq!(Report::take(dir.path()), Some(report));
        assert_eq!(Report::take(dir.path()), None);
    }
}
