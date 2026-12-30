//! The text a reply renders, worked out from its Markdown without laying it
//! out, so find counts matches where it paints them (#251).
//!
//! A reply's highlights index the text its `TextViewState` renders, which
//! exists only for replies laid out near the viewport. Counting matches in
//! the Markdown source instead put the two out of step whenever a match fell
//! inside syntax the reader never sees - `see [docs](https://x/docs) and
//! docs` counts three "docs" in the source and paints two, so the second
//! counted match painted the third. Counting over this text keeps the *n*th
//! counted match the *n*th painted one.
//!
//! The rules are `gpui-base`'s for its rendered text (`RenderedText`): marks
//! and escapes resolved, heading and list markers left out, a link as its
//! text and not its address, a footnote reference as its number with the
//! notes after everything else ([`Footnotes`]), images and HTML as nothing, a
//! soft line break as a space, each block - a quote and a table included -
//! ending in a newline, and table cells joined by a space. The tests hold this
//! against a real `TextViewState`, so a toolkit change that moves the rules
//! fails here rather than painting the wrong match.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::{DefaultHasher, Hash, Hasher};

use markdown::ParseOptions;
use markdown::mdast::FootnoteDefinition;
use markdown::mdast::Node;

/// The text `source` renders as. Markdown that fails to parse - which the
/// GFM parser does not do for ordinary text - falls back to the source.
pub(crate) fn plain_text(source: &str) -> String {
    // GFM without math: `gpui-base` parses math too, but turns math no
    // plugin claims back into prose, so `$5 and $10` renders as written.
    let Ok(root) = markdown::to_mdast(source, &ParseOptions::gfm())
    else {
        return source.to_owned();
    };
    let mut notes = Footnotes::default();
    notes.collect(&root);
    let mut out = String::new();
    push_block(&root, &mut notes, &mut out);
    notes.push_list(&mut out);
    out
}

/// The footnotes of a document, as GFM draws them: numbered in the order they
/// are first referenced, and listed after everything else in that order, each
/// followed by a `↩` per reference to it. A note nothing references is left
/// out.
#[derive(Default)]
struct Footnotes<'a> {
    notes:    HashMap<&'a str, Footnote<'a>>,
    /// The referenced notes, the one numbered `n` at `n - 1`.
    numbered: Vec<&'a str>,
}

struct Footnote<'a> {
    definition: &'a FootnoteDefinition,
    /// Its number, once something references it.
    number:     Option<usize>,
    references: usize,
}

impl<'a> Footnotes<'a> {
    /// Finds the definitions under `node`, wherever they are written. The
    /// first one of an identifier wins.
    ///
    /// One written directly inside another is not found, as in `gpui-base`:
    /// references to it stay as they were written.
    fn collect(&mut self, node: &'a Node) {
        for child in node.children().into_iter().flatten() {
            let Node::FootnoteDefinition(definition) = child
            else {
                self.collect(child);
                continue;
            };
            self.notes
                .entry(&definition.identifier)
                .or_insert(Footnote { definition,
                                      number: None,
                                      references: 0 });
            for block in &definition.children {
                self.collect(block);
            }
        }
    }

    /// Counts a reference to the note `identifier` and returns the note's
    /// number, or `None` when no such note is defined.
    fn reference(&mut self, identifier: &str) -> Option<usize> {
        let note = self.notes.get_mut(identifier)?;
        note.references += 1;
        if note.number.is_none() {
            self.numbered.push(&note.definition.identifier);
            note.number = Some(self.numbered.len());
        }
        note.number
    }

    /// Writes the list of notes. Their back links wait until every note is
    /// worked out, because a later note can reference an earlier one, and a
    /// note can bring in one that nothing before it referenced.
    fn push_list(&mut self, out: &mut String) {
        // Each note's text, up to where its back links go.
        let mut texts = Vec::new();
        while let Some(&identifier) = self.numbered.get(texts.len()) {
            let definition = self.notes[identifier].definition;
            // The links follow a closing paragraph's text, and take a
            // paragraph of their own after anything else.
            let (closing, blocks) = match definition.children.split_last() {
                Some((last @ Node::Paragraph(_), rest)) => (Some(last), rest),
                _ => (None, definition.children.as_slice()),
            };
            let mut text = String::new();
            for block in blocks {
                push_block(block, self, &mut text);
            }
            if let Some(paragraph) = closing {
                push_inlines(paragraph, self, &mut text);
                text.push(' ');
            }
            texts.push(text);
        }
        for (text, identifier) in texts.iter().zip(&self.numbered) {
            out.push_str(text);
            out.push('↩');
            for nth in 2..=self.notes[identifier].references {
                out.push_str(&format!(" ↩{nth}"));
            }
            out.push('\n');
        }
    }
}

fn push_block<'a>(node: &'a Node, notes: &mut Footnotes<'a>, out: &mut String) {
    let start = out.len();
    match node {
        // A list and its items add nothing of their own; a quote ends with a
        // newline after its last block, as every block does.
        Node::Root(_) | Node::List(_) | Node::ListItem(_) => {
            for child in node.children().into_iter().flatten() {
                push_block(child, notes, out);
            }
            return;
        }
        Node::Blockquote(_) => {
            for child in node.children().into_iter().flatten() {
                push_block(child, notes, out);
            }
        }
        Node::Paragraph(_) | Node::Heading(_) => push_inlines(node, notes, out),
        Node::Code(code) => out.push_str(&code.value),
        Node::Math(math) => out.push_str(&math.value),
        Node::Table(table) => {
            for row in &table.children {
                for (index, cell) in row.children().into_iter().flatten().enumerate() {
                    if index > 0 {
                        out.push(' ');
                    }
                    push_inlines(cell, notes, out);
                }
                out.push('\n');
            }
        }
        _ => {}
    }
    if out.len() > start {
        out.push('\n');
    }
}

fn push_inlines(node: &Node, notes: &mut Footnotes<'_>, out: &mut String) {
    for child in node.children().into_iter().flatten() {
        match child {
            // A line break inside a paragraph is a space; only a hard break
            // (two trailing spaces, or a backslash) ends a line.
            Node::Text(text) => {
                out.extend(text.value.chars().map(|c| if c == '\n' { ' ' } else { c }))
            }
            Node::InlineCode(code) => out.push_str(&code.value),
            Node::InlineMath(math) => out.push_str(&math.value),
            Node::Break(_) => out.push('\n'),
            Node::FootnoteReference(reference) => match notes.reference(&reference.identifier) {
                Some(number) => out.push_str(&number.to_string()),
                None => out.push_str(&format!("[^{}]", reference.identifier)),
            },
            Node::Image(_) | Node::ImageReference(_) | Node::Html(_) => {}
            other => push_inlines(other, notes, out),
        }
    }
}

/// [`plain_text`] per message, worked out again only when the message's
/// text changes - while a reply streams, that is the last one alone.
#[derive(Default)]
pub(crate) struct PlainTexts(HashMap<usize, (u64, String)>);

impl PlainTexts {
    /// The rendered text of message `index`, whose Markdown is `source`.
    pub(crate) fn get(&mut self, index: usize, source: &str) -> &str {
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        let fingerprint = hasher.finish();
        let entry = match self.0.entry(index) {
            Entry::Occupied(slot) => {
                let entry = slot.into_mut();
                if entry.0 != fingerprint {
                    *entry = (fingerprint, reply_text(source));
                }
                entry
            }
            Entry::Vacant(slot) => slot.insert((fingerprint, reply_text(source))),
        };
        &entry.1
    }

    /// Forgets messages at or past `len`: a reloaded conversation can bring
    /// a different message back at an index this still remembers.
    pub(crate) fn truncate(&mut self, len: usize) {
        self.0.retain(|&index, _| index < len);
    }
}

/// The text a reply renders: [`plain_text`] of the source the reply view is
/// given, which sets apart lines that are only a code span (#552).
fn reply_text(source: &str) -> String {
    plain_text(&crate::reply_markdown::own_line_code_spans(source))
}

#[cfg(test)]
mod tests;
