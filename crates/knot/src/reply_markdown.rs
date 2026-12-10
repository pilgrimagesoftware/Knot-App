//! What an agent reply's Markdown source needs before it is rendered (#552).
//!
//! Agents write for a terminal, where every line ending starts a new line.
//! `CommonMark` reads a single line ending inside a paragraph as a soft break,
//! drawn as a space, so a line written to stand alone joins the line before
//! it. Claude's "Insight" blocks show it most: each is fenced by two rules
//! written as inline code spans on their own lines, and the closing rule
//! becomes a lazy continuation of the last bullet or line above it, with any
//! text right after it joined on too:
//!
//! ```text
//! - point two
//! `─────────`            renders as   • point two ─────────
//! ```
//!
//! The fix is deliberately narrow. A line that is nothing but one inline code
//! span gets a blank line before and after it, which makes it a paragraph of
//! its own, where the terminal showed it. Ordinary prose wrapped across lines
//! still reflows, as Markdown readers expect, and nothing inside a fenced
//! code block or an indented code block is touched.
//!
//! Only the source handed to the renderer changes. The reply as the agent
//! wrote it is what Copy response copies.

use std::borrow::Cow;

/// `text` with every line that is only an inline code span set apart by
/// blank lines. Borrowed when there is no such line.
pub(crate) fn own_line_code_spans(text: &str) -> Cow<'_, str> {
    // Called for every reply on screen, every frame: almost every reply has
    // no such line, and those are handed back without copying a byte.
    if !text.lines().any(is_lone_code_span) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut changed = false;
    let mut fence: Option<Fence> = None;
    // Whether the next non-blank line needs a blank line put before it.
    let mut blank_after = false;
    // Whether the output so far ends with a blank line (or is empty).
    let mut at_blank = true;

    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let blank = content.trim().is_empty();

        if let Some(open) = fence {
            if open.closed_by(content) {
                fence = None;
            }
            out.push_str(line);
            at_blank = blank;
            continue;
        }
        if let Some(open) = Fence::opened_by(content) {
            fence = Some(open);
        }
        else if is_lone_code_span(content) {
            if !at_blank {
                out.push('\n');
                changed = true;
            }
            out.push_str(line);
            if !line.ends_with('\n') {
                // The last line, still streaming: nothing follows it yet.
                return finish(text, out, true);
            }
            blank_after = true;
            at_blank = false;
            continue;
        }
        if blank_after && !blank {
            out.push('\n');
            changed = true;
        }
        blank_after = false;
        out.push_str(line);
        at_blank = blank;
    }
    finish(text, out, changed)
}

fn finish(text: &str, out: String, changed: bool) -> Cow<'_, str> {
    if changed && out != text {
        Cow::Owned(out)
    }
    else {
        Cow::Borrowed(text)
    }
}

/// An open fenced code block: its fence character and how many of them.
#[derive(Debug, Clone, Copy)]
struct Fence {
    marker: char,
    len:    usize,
}

impl Fence {
    /// The fence `line` opens, if it opens one: three or more backticks or
    /// tildes after at most three spaces. A backtick fence's info string
    /// cannot itself hold a backtick, so ```` ```x``` ```` on its own line is
    /// an inline code span, not a fence.
    fn opened_by(line: &str) -> Option<Self> {
        let (indent, rest) = split_indent(line);
        if indent > 3 {
            return None;
        }
        let marker = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
        let info = rest.trim_start_matches(marker);
        // Both markers are one byte, so the bytes trimmed are the run length.
        let len = rest.len() - info.len();
        if len < 3 {
            return None;
        }
        (marker == '~' || !info.contains('`')).then_some(Self { marker, len })
    }

    /// Whether `line` closes this fence: at least as many of the same
    /// character, after at most three spaces, and nothing else.
    fn closed_by(self, line: &str) -> bool {
        let (indent, rest) = split_indent(line);
        let after = rest.trim_start_matches(self.marker);
        indent <= 3 && rest.len() - after.len() >= self.len && after.trim().is_empty()
    }
}

/// Whether `line` holds one inline code span and nothing else, at less than
/// four spaces of indentation (four or more is an indented code block, or a
/// nested list's text, and is left alone).
fn is_lone_code_span(line: &str) -> bool {
    let (indent, rest) = split_indent(line);
    if indent > 3 {
        return false;
    }
    let span = rest.trim_end();
    let after_open = span.trim_start_matches('`');
    // Everything before this index is a backtick, so it is a char boundary.
    let (open, after_open) = span.split_at(span.len() - after_open.len());
    if open.is_empty() {
        return false;
    }
    // The closing run is matched with `strip_suffix`, never by counting bytes
    // back from the end: the line can end in a multi-byte char, and cutting
    // inside one panicked on the render path (#579).
    let Some(inner) = after_open.strip_suffix(open)
    else {
        return false;
    };
    // `inner` cannot start with a backtick: the whole opening run was taken.
    // The span ends with exactly the opening run, and no run of that length
    // closes it early.
    !inner.ends_with('`') && !has_run_of(inner, open.len()) && !inner.trim().is_empty()
}

/// Whether `text` holds a run of exactly `len` backticks.
fn has_run_of(text: &str, len: usize) -> bool {
    text.split(|c| c != '`').any(|run| run.len() == len)
}

/// The width of `line`'s leading spaces (a tab counting as four), and the
/// rest of it.
fn split_indent(line: &str) -> (usize, &str) {
    let rest = line.trim_start_matches([' ', '\t']);
    let indent = line.chars()
                     .take_while(|c| matches!(c, ' ' | '\t'))
                     .map(|c| if c == '\t' { 4 } else { 1 })
                     .sum();
    (indent, rest)
}

#[cfg(test)]
mod tests;
