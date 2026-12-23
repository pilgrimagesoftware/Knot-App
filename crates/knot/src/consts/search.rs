//! Conversation find and file-finder limits.

/// The largest compiled program a conversation find's regular expression may
/// build (#251), in bytes. A pattern past it is reported as invalid rather
/// than stalling every keystroke.
pub(crate) const FIND_REGEX_SIZE_LIMIT: usize = 1 << 20;

/// Frames a find keeps trying to scroll to a match inside a reply or a
/// context summary whose Markdown is still being parsed (#663). One just
/// opened or laid out for the first time, over `TextView`'s 4 KiB
/// synchronous limit, parses on a background task and renders no text until
/// it lands; about a second at 60 Hz covers that, and a find that never sees
/// the text gives up instead of polling for ever.
pub(crate) const FIND_REVEAL_FRAMES: usize = 60;

/// Matches the file finder and `@` ranking keep (#5): the reference's
/// `maxResults`.
pub(crate) const FUZZY_MAX_RESULTS: usize = 50;
/// Paths ranked between checks that a search is still wanted.
pub(crate) const FILE_SEARCH_BATCH: usize = 4096;
/// The finder's wait after the query last changed: the reference's debounce.
pub(crate) const FILE_FINDER_DEBOUNCE_MS: u64 = 150;

/// How many characters of a pinned message's first line the pin strip copies
/// (#526). Only bounds the per-frame copy: the strip truncates to its width.
pub(crate) const PIN_PREVIEW_MAX_CHARS: usize = 160;

/// How many characters of the agent's text a permission prompt shows, each
/// then written through `knot_git::visible` on one line: the call's name,
/// what it would run with, and an option's own wording. The caps keep an
/// agent from filling the prompt, or pushing its buttons out of view.
pub(crate) const PERMISSION_TITLE_MAX_CHARS: usize = 160;
pub(crate) const PERMISSION_INPUT_MAX_CHARS: usize = 400;
pub(crate) const PERMISSION_OPTION_MAX_CHARS: usize = 80;
