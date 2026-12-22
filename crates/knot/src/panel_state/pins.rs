//! The messages the user has pinned in a conversation (#526), and what the
//! panel's pin strip shows for each.
//!
//! A pin is a message index. `PanelState::messages` only grows, so an index
//! names the same message for the life of the session; the strip reads the
//! message as it draws, so a reply pinned mid-stream shows its latest text.
//! Pins are not persisted: see the `pin-messages` change's design.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "Pinning messages".

use std::time::SystemTime;

use super::message::PanelMessage;
use super::state::PanelState;
use crate::consts::PIN_PREVIEW_MAX_CHARS;

/// Who wrote a pinned message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinAuthor {
    /// A prompt: the user's own, or a message another agent sent in.
    User,
    /// The agent's response.
    Agent,
}

/// One row of the pin strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedMessage {
    /// The message's index in `PanelState::messages`, which is also its row
    /// in the conversation list.
    pub index:   usize,
    pub author:  PinAuthor,
    /// When it was sent, when that is known.
    pub sent_at: Option<SystemTime>,
    /// Its first non-blank line, without Markdown heading or quote markers.
    pub preview: String,
}

/// Who wrote `message`, or `None` when it cannot be pinned: only prompts and
/// responses are conversation text. Cards, notices and errors are not, which
/// is also why find skips them.
pub fn pin_author(message: &PanelMessage) -> Option<PinAuthor> {
    match message {
        PanelMessage::User(_) => Some(PinAuthor::User),
        PanelMessage::Assistant(_) => Some(PinAuthor::Agent),
        PanelMessage::ToolCall(_)
        | PanelMessage::Shell(_)
        | PanelMessage::Error(_)
        | PanelMessage::Notice(_)
        | PanelMessage::ContextSummary(_) => None,
    }
}

/// The first non-blank line of `text`, without leading Markdown heading,
/// quote or list markers, cut to [`PIN_PREVIEW_MAX_CHARS`] characters.
///
/// The cut only bounds what is copied per frame; the strip itself truncates
/// to the width it has.
pub fn first_line(text: &str) -> String {
    let line = text.lines()
                   .map(str::trim)
                   .find(|line| !line.is_empty())
                   .unwrap_or_default();
    let line = line.trim_start_matches(['#', '>', '-', '*', ' ']);
    line.chars().take(PIN_PREVIEW_MAX_CHARS).collect()
}

impl PanelState {
    /// Whether message `index` is pinned.
    pub fn is_pinned(&self, index: usize) -> bool {
        self.pins.contains(&index)
    }

    /// Pins message `index`, or unpins it if it already is. A message that
    /// cannot be pinned, or an index past the end, is ignored. Re-pinning
    /// moves a message to the front of the strip.
    pub fn toggle_pin(&mut self, index: usize) {
        if self.is_pinned(index) {
            self.unpin(index);
        }
        else if self.messages.get(index).and_then(pin_author).is_some() {
            self.pins.insert(0, index);
        }
    }

    /// Unpins message `index`; nothing happens if it is not pinned.
    pub fn unpin(&mut self, index: usize) {
        self.pins.retain(|pinned| *pinned != index);
    }

    /// What the strip shows, most recently pinned first.
    pub fn pinned_messages(&self) -> Vec<PinnedMessage> {
        self.pins
            .iter()
            .filter_map(|&index| {
                let message = self.messages.get(index)?;
                let author = pin_author(message)?;
                let text = match message {
                    PanelMessage::User(text) | PanelMessage::Assistant(text) => text,
                    _ => return None,
                };
                Some(PinnedMessage { index,
                                     author,
                                     sent_at: self.sent_at.get(index).copied().flatten(),
                                     preview: first_line(text) })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
