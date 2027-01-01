//! Opt-in error, trace and log reporting to Sentry.
//!
//! Contract: `openspec/changes/sentry-error-reporting`. Two rules hold
//! everything here: nothing leaves the machine while the user's setting is
//! off, and nothing a user or agent wrote leaves it at all. Only Knot's own
//! `tracing` events are forwarded, and their messages are fixed text.

mod consts;
mod gate;
mod init;
mod scrub;
#[cfg(test)]
mod tests;

pub use init::{Guard, available, init, set_enabled};
