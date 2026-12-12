//! The platform's application-data folder, for files that aren't settings
//! documents: the updater's install report (#9, design D6).
//!
//! Not [`crate::settings::StorePaths`], for the reason [`crate::log_dir`]
//! gives: that type's folders hold settings documents only.

use std::path::PathBuf;

use directories::ProjectDirs;

use crate::consts::{APP_NAME, ORG_NAME, ORG_QUALIFIER};

/// `~/Library/Application Support/<app>` on macOS,
/// `~/.local/share/<app>` on Linux; `None` when no home directory can be
/// resolved.
#[must_use]
pub fn app_data_dir() -> Option<PathBuf> {
    ProjectDirs::from(ORG_QUALIFIER, ORG_NAME, APP_NAME).map(|dirs| dirs.data_dir().to_path_buf())
}
