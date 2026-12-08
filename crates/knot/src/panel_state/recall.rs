//! Recalling the prompt whose turn is still running (#561): which prompt can
//! be recalled, what goes back into the composer, and the "Recalled" mark the
//! prompt keeps in the conversation.
//!
//! The agent has already read the prompt and ACP has no way to take it back,
//! so a recalled prompt stays in the conversation, marked, with whatever
//! partial response it got. Stopping the turn and filling the composer are
//! the window's part; see `workspace_window::panel::prompt::recall`.
//!
//! Like pins, the marks are message indices and are not persisted: on a
//! restored session the replayed prompt shows unmarked.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "Recalling a prompt".

use std::path::PathBuf;

use super::message::PanelMessage;
use super::state::PanelState;

/// What the user wrote, as the composer held it: the text they typed and the
/// files they attached.
///
/// Kept apart from the prompt as sent, which also carries each attachment as
/// an `Attached:` line and the output of any `!` command run since the last
/// prompt. Recall gives back the draft, so the attachments return as chips
/// and the command output, which the agent has already seen, is not pasted
/// into the composer as if the user had typed it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PromptDraft {
    pub text:        String,
    pub attachments: Vec<PathBuf>,
}

impl PromptDraft {
    /// A draft of plain text with nothing attached: a prompt that did not
    /// come from the composer, such as a broadcast.
    pub fn text(text: impl Into<String>) -> Self {
        Self { text:        text.into(),
               attachments: Vec::new(), }
    }

    /// This draft's text put back in front of `existing`, what the composer
    /// already holds, with a blank line between. The user's new draft is
    /// never dropped: the recalled prompt comes first because it was written
    /// first.
    pub fn merged_with(&self, existing: &str) -> String {
        let existing = existing.trim();
        if existing.is_empty() {
            return self.text.clone();
        }
        format!("{}\n\n{existing}", self.text)
    }
}

impl PanelState {
    /// Records a prompt the user can recall while its turn runs. As
    /// [`Self::push_prompt`], with the draft it came from.
    pub fn push_recallable_prompt(&mut self, text: String, follow: bool, draft: PromptDraft) {
        self.push_prompt(text, follow);
        self.recall_draft = Some((self.messages.len() - 1, draft));
    }

    /// The prompt that can be recalled now, by its index: the one that
    /// started the running turn, until it is recalled.
    ///
    /// `None` once the turn ends, for a prompt Knot sent of its own accord
    /// (it has no draft), and once another prompt has been steered into the
    /// turn: the latest prompt is then the steered one, which cannot be
    /// taken back on its own.
    pub fn recallable_prompt(&self) -> Option<usize> {
        if !self.turn_active {
            return None;
        }
        let (index, _) = self.recall_draft.as_ref()?;
        let latest_prompt = self.messages
                                .iter()
                                .rposition(|message| matches!(message, PanelMessage::User(_)));
        (latest_prompt == Some(*index) && !self.is_recalled(*index)).then_some(*index)
    }

    /// Marks the prompt at `index` recalled and returns its draft. `None`,
    /// and nothing marked, unless `index` is [`Self::recallable_prompt`] -
    /// so a click on a stale control, or a second press, does nothing.
    pub fn recall(&mut self, index: usize) -> Option<PromptDraft> {
        if self.recallable_prompt() != Some(index) {
            return None;
        }
        self.recalled.push(index);
        self.recall_draft.take().map(|(_, draft)| draft)
    }

    /// Whether the prompt at `index` was recalled.
    pub fn is_recalled(&self, index: usize) -> bool {
        self.recalled.contains(&index)
    }
}

#[cfg(test)]
mod tests;
