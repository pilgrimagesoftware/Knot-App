//! The updater's lines in the application log.

use std::fmt::Display;

/// Writes one `app updates:` line to the application log.
///
/// The application log *is* stderr: `app_log` points it at the log file in a
/// packaged app. Every updater line goes through here, so the module adds one
/// allowed `eprintln!` rather than one per message.
#[allow(clippy::print_stderr)] // stderr is the application log; see above.
pub(super) fn line(message: impl Display) {
    eprintln!("app updates: {message}");
}
