/// Compiled in by a release build; a debug build without one reads it at run
/// time.
pub(crate) const DSN_ENV: &str = "SENTRY_DSN";

/// `tracing` targets forwarded to Sentry start with this: Knot's own crates.
/// A dependency's events may carry anything, so none of them are sent.
pub(crate) const OWN_TARGET_PREFIX: &str = "knot";

pub(crate) const DEBUG_TRACE_RATE: f32 = 1.0;
pub(crate) const RELEASE_TRACE_RATE: f32 = 0.1;

/// Sent in place of the machine's host name, which often names its owner.
pub(crate) const SERVER_NAME: &str = "knot";

pub(crate) const WITHHELD_PANIC: &str = "panic message withheld";

/// Prefixes that mark a word as a credential.
pub(crate) const SECRET_PREFIXES: [&str; 5] = ["knot_", "sk-", "ghp_", "github_pat_", "sntrys_"];

/// A word this long mixing letters and digits is taken for a token or id.
pub(crate) const SECRET_MIN_LEN: usize = 20;
