//! The pattern that finds a Knot credential in text, for every scrubber that
//! keeps them out of logs and reports.
//!
//! The credentials themselves are issued by `knot-mcp`; the pattern lives
//! here so `knot-acp`, which logs what adapters send, can use the same one
//! without depending on the server.

use crate::consts::CREDENTIAL_PREFIXES;

/// The fewest characters after a prefix that the pattern takes for a
/// credential.
pub const MIN_TOKEN_CHARS: usize = 16;

/// A regular expression matching a credential of any kind Knot issues.
///
/// Built from [`CREDENTIAL_PREFIXES`], so a new kind or a changed prefix is
/// redacted without anyone editing a pattern by hand. Text rather than a
/// compiled `Regex`: callers match bytes or `str`. No word boundary in front,
/// so a credential glued to the end of another word is redacted too.
#[must_use]
pub fn pattern() -> String {
    let prefixes: Vec<String> = CREDENTIAL_PREFIXES.iter()
                                                   .map(|prefix| escape(prefix))
                                                   .collect();
    format!("(?:{})[A-Za-z0-9_-]{{{MIN_TOKEN_CHARS},}}",
            prefixes.join("|"))
}

/// How far past a cut a line must be read so a credential starting before
/// the cut is seen whole enough for [`pattern`] to match it: the longest
/// prefix and [`MIN_TOKEN_CHARS`].
#[must_use]
pub fn redaction_margin() -> usize {
    CREDENTIAL_PREFIXES.iter()
                       .map(|prefix| prefix.len())
                       .max()
                       .unwrap_or(0)
    + MIN_TOKEN_CHARS
}

/// `text` with every character that is not a letter, digit or underscore
/// escaped, so a prefix matches only itself.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if !(character.is_ascii_alphanumeric() || character == '_') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}
