//! The application log files.

/// The application log, in `knot_core::log_dir()`: whatever the process
/// wrote to stderr, when that was not a terminal (`app_log`).
pub(crate) const APP_LOG_FILE_NAME: &str = "knot.log";

/// The replace helper's log, in `knot_core::log_dir()`, appended to by each
/// install. The helper runs after Knot quits, so it can't use the
/// application log; it only writes here when its report can't be saved.
/// macOS-only, because the helper is.
#[cfg(target_os = "macos")]
pub(crate) const UPDATE_HELPER_LOG_FILE_NAME: &str = "update-helper.log";

/// The previous run's application log, kept beside the current one.
pub(crate) const APP_LOG_PREVIOUS_FILE_NAME: &str = "knot.log.1";

/// How long a panic or an exit waits for stderr's last lines to reach the
/// application log. The stamping thread takes microseconds; this bounds a
/// stuck one, which must not hold up a quit.
pub(crate) const APP_LOG_FLUSH_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(500);

/// The size the application log may reach before it is rotated: the current
/// file becomes [`APP_LOG_PREVIOUS_FILE_NAME`] and an empty one is started.
/// The log otherwise grew for as long as Knot ran, at whatever rate adapters
/// and servers wrote to stderr.
pub(crate) const APP_LOG_MAX_BYTES: u64 = 32 * 1024 * 1024;

/// The most of one stderr line the stamping thread holds and writes; the
/// rest of a longer line is skipped. A backstop for writers that do not cut
/// their own lines - adapter lines are already cut far shorter by `knot-acp`.
/// Unix only, like the stamping thread that reads it: elsewhere stderr is
/// never redirected.
#[cfg(unix)]
pub(crate) const APP_LOG_MAX_LINE_BYTES: usize = 16 * 1024;
