//! Whether each context summary in the conversation is drawn open (#610).
//!
//! A summary is collapsed until the user opens it, so only the opened ones
//! are stored, for the reason `tool_call_collapsed` stores only overrides.
//! They are keyed by message index: `PanelState::messages` only grows, so an
//! index names the same message for the life of the session, as a pin's does.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "A context summary is
//! collapsed".

use super::message::PanelMessage;
use super::state::PanelState;

impl PanelState {
    /// Whether the context summary at `index` is drawn open.
    pub fn is_context_summary_expanded(&self, index: usize) -> bool {
        self.summaries_expanded.contains(&index)
    }

    /// Opens or closes the context summary at `index`. Any other index is
    /// ignored: the choice means nothing against a message that is not one.
    pub fn toggle_context_summary(&mut self, index: usize) {
        if !matches!(self.messages.get(index),
                     Some(PanelMessage::ContextSummary(_)))
        {
            return;
        }
        if !self.summaries_expanded.remove(&index) {
            self.summaries_expanded.insert(index);
        }
    }

    /// Opens the context summary at `index`, leaving an open one open: what
    /// find does to show a match inside it (#663). Any other index is
    /// ignored, as for [`Self::toggle_context_summary`].
    pub fn expand_context_summary(&mut self, index: usize) {
        if matches!(self.messages.get(index),
                    Some(PanelMessage::ContextSummary(_)))
        {
            self.summaries_expanded.insert(index);
        }
    }
}
