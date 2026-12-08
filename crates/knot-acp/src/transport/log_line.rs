//! How much of an adapter's line reaches the log.

use std::borrow::Cow;

use crate::consts::MAX_LOGGED_LINE_BYTES;

/// `line` as it is logged: whole when short, otherwise its first
/// [`MAX_LOGGED_LINE_BYTES`] - cut at a character boundary - and its full
/// length, so a log line stays readable and its size is still known.
pub(crate) fn loggable(line: &str) -> Cow<'_, str> {
    bounded(line, MAX_LOGGED_LINE_BYTES)
}

fn bounded(line: &str, max: usize) -> Cow<'_, str> {
    if line.len() <= max {
        return Cow::Borrowed(line);
    }
    let mut end = max;
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    Cow::Owned(format!("{}… [{} bytes]", &line[..end], line.len()))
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
}
