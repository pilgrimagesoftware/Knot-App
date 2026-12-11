//! The updater's lines in the application log.

use std::fmt::Display;

/// Writes one `app updates:` line to the application log.
///
/// The application log *is* stderr: `app_log` points it at the log file in a
/// packaged app. Every updater line goes through here, so the module adds one
/// allowed `eprintln!` rather than one per message. Tests read the lines back
/// with [`take_for_test`].
#[allow(clippy::print_stderr)] // stderr is the application log; see above.
pub(crate) fn line(message: impl Display) {
    let message = message.to_string();
    #[cfg(test)]
    CAPTURED.with_borrow_mut(|lines| lines.push(message.clone()));
    eprintln!("app updates: {message}");
}

#[cfg(test)]
thread_local! {
    /// Per thread, so parallel tests don't see each other's lines. A GPUI
    /// test runs its foreground and background work on its own thread.
    static CAPTURED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The lines logged on this thread since the last call.
#[cfg(test)]
pub(crate) fn take_for_test() -> Vec<String> {
    CAPTURED.with_borrow_mut(std::mem::take)
}
