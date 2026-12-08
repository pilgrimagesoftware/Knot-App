//! Bounds on what one adapter subprocess can make Knot hold or write.
//!
//! An adapter relays text from a model and its tools, so nothing it sends is
//! assumed to be a reasonable size. The values were chosen for batch 5:
//! generous next to real traffic, small enough that one connection cannot
//! grow without limit.

/// The longest stdout or stderr line read from an adapter. A longer one is
/// dropped - with a short note in the log - and the connection carries on.
/// Large, because a tool result arrives as one JSON line.
pub(crate) const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// The most of one adapter line written to Knot's log. Lines are logged for
/// diagnosis, and the start of one says what it was.
pub(crate) const MAX_LOGGED_LINE_BYTES: usize = 2 * 1024;

/// The most permission requests and questions one connection may have
/// waiting for the user at once. One more is answered with an error rather
/// than queued.
pub(crate) const MAX_PENDING_INPUTS: usize = 64;
