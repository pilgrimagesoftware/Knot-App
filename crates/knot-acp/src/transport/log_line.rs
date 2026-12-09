//! How much of an adapter's line reaches the log.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;

use crate::consts::MAX_LOGGED_LINE_BYTES;

/// `line` as it is logged: whole when short, otherwise its first
/// [`MAX_LOGGED_LINE_BYTES`] - cut at a character boundary - and its full
/// length, so a log line stays readable and its size is still known.
pub(crate) fn loggable(line: &str) -> Cow<'_, str> {
    bounded(line, MAX_LOGGED_LINE_BYTES)
}

/// Knot's credentials, by the pattern every scrubber shares.
static CREDENTIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&knot_core::credential::pattern()).expect("built from fixed prefixes")
});

fn bounded(line: &str, max: usize) -> Cow<'_, str> {
    if line.len() <= max {
        return Cow::Borrowed(line);
    }
    // Redacted before the cut, never after: a credential the cut ran through
    // would be left as its prefix and a few characters, too short for the
    // pattern. Only as far past the cut as a credential starting before it
    // can need, so a long line is not scanned whole.
    let window = char_floor(line, max + knot_core::credential::redaction_margin());
    let redacted = CREDENTIAL.replace_all(&line[..window], "<knot-credential>");
    let end = char_floor(&redacted, max);
    Cow::Owned(format!("{}… [{} bytes]", &redacted[..end], line.len()))
}

/// The largest character boundary in `text` at or below `at`.
fn char_floor(text: &str, at: usize) -> usize {
    let mut end = at.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::{bounded, loggable};
    use crate::consts::MAX_LOGGED_LINE_BYTES;

    #[test]
    fn a_short_line_is_logged_whole() {
        assert_eq!(loggable("{\"jsonrpc\":\"2.0\"}"), "{\"jsonrpc\":\"2.0\"}");
    }

    /// A megabyte of junk is cut to the cap, and says how long it was.
    #[test]
    fn a_long_line_is_cut_and_says_its_length() {
        let junk = "x".repeat(1024 * 1024);

        let logged = loggable(&junk);

        assert!(logged.len() < MAX_LOGGED_LINE_BYTES + 32,
                "{} bytes",
                logged.len());
        assert!(logged.ends_with(&format!("[{} bytes]", junk.len())),
                "{logged}");
    }

    /// The cut never splits a character.
    #[test]
    fn the_cut_falls_on_a_character_boundary() {
        assert_eq!(bounded("aé", 2), "a… [3 bytes]");
    }

    /// #574 review: a credential the cut runs through is redacted, not left
    /// as its prefix and the first few characters of the token.
    #[test]
    fn a_credential_across_the_cut_is_redacted_not_cut_short() {
        let prefix = knot_core::consts::AGENT_TOOL_PREFIX;
        let token = "A1b2C3d4E5f6G7h8I9j0K1l2";
        // The prefix and five token characters before the cut.
        let mut line = "x".repeat(MAX_LOGGED_LINE_BYTES - prefix.len() - 5);
        line.push_str(prefix);
        line.push_str(token);
        line.push_str(&"y".repeat(4096));

        let logged = loggable(&line);

        assert!(!logged.contains(prefix),
                "the prefix survived: ...{}",
                &logged[logged.len().saturating_sub(60)..]);
        assert!(!logged.contains(&token[..5]), "token characters survived");
        assert!(logged.ends_with(&format!("[{} bytes]", line.len())));
    }
}
