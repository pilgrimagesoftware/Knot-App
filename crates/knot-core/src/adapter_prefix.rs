//! Where Knot installs the ACP adapters it installs itself (#558).
//!
//! An npm-published adapter used to go in with `npm install -g`, which
//! writes to npm's global prefix. On a distribution's packaged Node.js that
//! prefix is `/usr`, owned by root, so the install failed with `EACCES` and a
//! panel agent could never start. Knot does not escalate to get around that:
//! it installs into a prefix it owns instead.
//!
//! Not part of [`crate::settings::StorePaths`], for the reason
//! [`crate::log_dir`] gives: that type's directories hold settings
//! documents, and an installed program is not one. It is also not the cache
//! directory: a cache is what the system deletes first, and an adapter
//! deleted from under a running agent is a broken session, not a cache miss.

use std::path::PathBuf;

use directories::ProjectDirs;

use crate::consts::{ADAPTER_PREFIX_DIR, APP_NAME, ORG_NAME, ORG_QUALIFIER};

/// The npm prefix Knot installs adapters into, or `None` when no home
/// directory can be resolved.
///
/// The platform's data directory, which the user owns: on Linux
/// `~/.local/share/<app>/adapters`, on macOS
/// `~/Library/Application Support/<app>/adapters`. An install puts the
/// executables in its `bin` directory.
#[must_use]
pub fn adapter_prefix() -> Option<PathBuf> {
    ProjectDirs::from(ORG_QUALIFIER, ORG_NAME, APP_NAME).map(|dirs| {
                                                            dirs.data_dir().join(ADAPTER_PREFIX_DIR)
                                                        })
}

#[cfg(test)]
mod tests {
    use super::adapter_prefix;

    /// Asserts the shape only, never creating it: a test must not leave a
    /// directory in the user's real data directory.
    #[test]
    fn the_prefix_is_a_named_directory_under_the_app_data_directory() {
        let Some(prefix) = adapter_prefix()
        else {
            // No home directory - a sandboxed build server, not a failure.
            return;
        };
        assert!(prefix.is_absolute(), "{}", prefix.display());
        assert!(prefix.ends_with(crate::consts::ADAPTER_PREFIX_DIR));
    }
}
