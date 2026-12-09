//! What a permission request is about, as the prompt shows it: the call's
//! name, what kind of tool it is, and what it would run with.
//!
//! The request's own `toolCall` is read first, then the tool-call card the
//! conversation already holds for the same id: an adapter may send either.
//! The text is the agent's; escaping it is the view's job.

use knot_acp::PermissionRequest;
use serde_json::Value;

use super::state::PanelState;

/// A permission request's subject, unescaped.
#[derive(Debug, Clone, PartialEq)]
pub struct PermissionSubject {
    /// The call's name: see [`PanelState::display_name`].
    pub title: String,
    /// The tool's kind (`execute`, `edit`, ...), when either source says.
    pub kind:  Option<String>,
    /// What the tool would run with, when either source says.
    pub input: Option<Value>,
}

impl PanelState {
    /// The subject of `request`.
    pub fn permission_subject(&self, request: &PermissionRequest) -> PermissionSubject {
        let card = self.tool_call(&request.tool_call_id);
        let kind = request.tool_kind
                          .clone()
                          .or_else(|| card.map(|card| card.kind.clone()))
                          .filter(|kind| !kind.is_empty());
        let input = request.raw_input
                           .clone()
                           .or_else(|| card.and_then(|card| card.raw_input.clone()));
        PermissionSubject { title: self.display_name(request),
                            kind,
                            input }
    }
}
