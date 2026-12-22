//! Folding an ACP session's update stream into [`PanelState`]: one event at a
//! time, in the order the session reported them.

use knot_acp::SessionEvent;
use knot_acp::SessionUpdate;
use knot_acp::ToolCallContent;

use super::harness::UserChunk;
use super::harness::classify_user_chunk;
use super::message::PanelMessage;
use super::message::SubagentItem;
use super::message::ToolCallCard;
use super::message::render_json;
use super::state::PanelState;
use super::subagent::parent_tool_use_id;

impl PanelState {
    /// Applies one event from the session's ordered stream.
    pub fn apply(&mut self, event: SessionEvent) {
        match event {
            SessionEvent::Update(update) => self.apply_update(update),
            SessionEvent::PermissionRequest(request) => self.request_input(request.into()),
            SessionEvent::Question(request) => self.request_input(request.into()),
            SessionEvent::InputResolved { rpc_id } => self.forget_input(&rpc_id),
            // The client answers every request still pending with Deny as
            // the session ends, but reports those answers after `Ended`,
            // which is the last event the drain reads - so nothing would
            // otherwise take them off screen (#344).
            SessionEvent::Ended(cause) => {
                self.ended = Some(cause);
                self.release_subagent_orphans();
                self.clear_inputs();
            }
        }
    }

    /// Scan a tool call's content for pull request URLs as it is folded in.
    ///
    /// Here rather than over the rendered card because this runs once per
    /// event, on the ACP drain, and the card is redrawn every frame. Only
    /// text is scanned: a diff's body is a patch, not output an agent
    /// printed.
    fn note_pull_requests_in(&mut self, content: &[ToolCallContent]) {
        for item in content {
            if let ToolCallContent::Text(text) = item {
                self.note_pull_request_urls(text);
            }
        }
    }

    fn apply_update(&mut self, update: SessionUpdate) {
        match update {
            SessionUpdate::Usage { used, size } if size > 0 => {
                self.context_usage = Some((used, size));
                if self.turn_active {
                    self.turn_tally.note_context(used);
                }
            }
            SessionUpdate::Usage { .. } => {}
            SessionUpdate::TextDelta { text, meta } => {
                // A subagent's text counts too: it is work the turn did.
                if self.turn_active {
                    self.turn_tally.add_text(&text);
                }
                match parent_tool_use_id(meta.as_ref()) {
                    Some(parent) => self.deliver_to_subagent(parent, SubagentItem::Text(text)),
                    None => self.append_text(text),
                }
            }
            SessionUpdate::UserMessageChunk { text, meta } => {
                self.append_user_chunk(text, meta.as_ref());
            }
            SessionUpdate::ToolCallStart { tool_call_id,
                                           kind,
                                           title,
                                           status,
                                           content,
                                           raw_input,
                                           meta, } => {
                self.note_pull_requests_in(&content);
                let parent = parent_tool_use_id(meta.as_ref());
                let card = ToolCallCard { id: tool_call_id,
                                          kind,
                                          title,
                                          status,
                                          content,
                                          raw_input,
                                          meta,
                                          subagent: Vec::new() };
                if self.turn_active {
                    self.turn_tally.measure_tool_call(&card);
                }
                match parent {
                    Some(parent) => {
                        self.deliver_to_subagent(parent, SubagentItem::ToolCall(Box::new(card)))
                    }
                    None => {
                        let id = card.id.clone();
                        self.push_message(PanelMessage::ToolCall(Box::new(card)));
                        self.adopt_subagent_items(&id);
                    }
                }
            }
            SessionUpdate::ToolCallUpdate { tool_call_id,
                                            status,
                                            title,
                                            content,
                                            raw_input,
                                            meta, } => {
                self.note_pull_requests_in(&content);
                let mut failed_now = false;
                let (input_arrived, content_arrived) = (raw_input.is_some(), !content.is_empty());
                let turn_active = self.turn_active;
                let mut tally = std::mem::take(&mut self.turn_tally);
                if let Some(card) = self.tool_call_mut(&tool_call_id) {
                    // Absent fields mean "unchanged", per the ACP spec's
                    // partial updates - only overwrite what arrived.
                    if let Some(status) = status {
                        failed_now = status == "failed" && card.status != "failed";
                        card.status = status;
                    }
                    if let Some(title) = title {
                        card.title = title;
                    }
                    if !content.is_empty() {
                        card.content = content;
                    }
                    // Same rule, and the one that matters most here: the
                    // completion update carries a *narrower* `_meta` than the
                    // start did - Claude Code's stamps `subagent: true` on the
                    // start and only `toolName` on the finish. Overwriting
                    // unconditionally would erase the marker a recognizer
                    // reads, so an absent field leaves what is already known.
                    if raw_input.is_some() {
                        card.raw_input = raw_input;
                    }
                    if meta.is_some() {
                        card.meta = meta;
                    }
                    // Only what this update carried is counted again (#531's
                    // sizes, without recounting the whole card each time).
                    if turn_active {
                        tally.update_tool_call(card, input_arrived, content_arrived);
                    }
                }
                self.turn_tally = tally;
                if failed_now {
                    self.failure_reopens(&tool_call_id);
                }
            }
            // Neither of these is a `sessionUpdate` kind any real agent
            // emits (results and diffs ride on `tool_call_update`'s
            // `content`), but `acp-client`'s streaming requirement names
            // them as distinguished events, so they fold into the same
            // card content rather than being dropped.
            SessionUpdate::ToolCallResult { tool_call_id,
                                            output, } => {
                let rendered = render_json(&output);
                self.note_pull_request_urls(&rendered);
                let turn_active = self.turn_active;
                let mut tally = std::mem::take(&mut self.turn_tally);
                if let Some(card) = self.tool_call_mut(&tool_call_id) {
                    let item = ToolCallContent::Text(rendered);
                    if turn_active {
                        tally.append_tool_output(card, &item);
                    }
                    card.content.push(item);
                }
                self.turn_tally = tally;
            }
            SessionUpdate::Diff { path, diff } => {
                if let Some(PanelMessage::ToolCall(card)) =
                    self.messages
                        .iter_mut()
                        .rev()
                        .find(|m| matches!(m, PanelMessage::ToolCall(_)))
                {
                    let item = ToolCallContent::Diff { path,
                                                       old_text: None,
                                                       new_text: diff };
                    if self.turn_active {
                        self.turn_tally.append_tool_output(card, &item);
                    }
                    card.content.push(item);
                }
            }
            // The tool call/message list already reflects the turn's last
            // known state; ending the turn flips the last response from
            // "track toggle" to "response action bar". A turn the agent
            // stopped early also says why (#22): otherwise it reads as an
            // agent that announced work and went idle.
            SessionUpdate::TurnEnd { stop_reason } => {
                self.turn_active = false;
                self.turn_ended_at = Some(std::time::SystemTime::now());
                self.release_subagent_orphans();
                self.clear_inputs();
                if let Some(notice) = stop_notice(&stop_reason) {
                    self.push_notice(notice);
                }
            }
            SessionUpdate::ConfigOptionUpdate { config_options } => {
                self.config_options = config_options;
            }
            SessionUpdate::Unknown { .. } => {}
        }
    }

    /// Folds a replayed piece of one of the user's messages into the
    /// conversation, joining it to the user message before it when that is
    /// the last one (a long prompt arrives in several chunks).
    ///
    /// Only between turns. `session/load` replays with no turn in flight,
    /// and a live prompt is already in the conversation - Knot records what
    /// it sends, because the stream never echoes it - so an adapter that did
    /// echo one mid-turn would otherwise show it twice. Nor does it start a
    /// turn the way `push_user_message` does: a replayed prompt was answered
    /// long ago.
    /// A replayed user chunk: the user's words join the current prompt
    /// bubble, and what the agent's harness injected does not - it becomes a
    /// compact notice, or nothing (see `harness`).
    fn append_user_chunk(&mut self, text: String, meta: Option<&serde_json::Value>) {
        if self.turn_active {
            return;
        }
        match classify_user_chunk(&text, meta) {
            UserChunk::Human => self.append_user_text(text),
            UserChunk::Hidden => {}
            UserChunk::Notice(notice) => self.push_message(PanelMessage::Notice(notice)),
            UserChunk::ContextSummary(summary) => {
                self.push_message(PanelMessage::ContextSummary(summary));
            }
        }
    }

    fn append_user_text(&mut self, text: String) {
        if let Some(PanelMessage::User(existing)) = self.messages.last_mut() {
            existing.push_str(&text);
        }
        else {
            self.push_message(PanelMessage::User(text));
        }
    }

    /// Appends `text` to the current streaming message, starting a new one
    /// only when the last message isn't plain text (e.g. it's a tool call,
    /// or this is the first message) - per the "Rapid successive text
    /// deltas" scenario: deltas accumulate into one message, not several.
    fn append_text(&mut self, text: String) {
        if let Some(PanelMessage::Assistant(existing)) = self.messages.last_mut() {
            existing.push_str(&text);
        }
        else {
            self.push_message(PanelMessage::Assistant(text));
        }
    }
}

/// The notice a turn that ended for `reason` adds to the conversation, or
/// `None` when there is nothing to say: the agent finished, the user's own
/// Stop cancelled it, or the prompt failed - which the conversation already
/// shows as the error itself.
pub(super) fn stop_notice(reason: &knot_acp::StopReason) -> Option<String> {
    use knot_acp::StopReason;
    let key = match reason {
        StopReason::EndTurn | StopReason::Cancelled | StopReason::Error => return None,
        StopReason::MaxTokens => "panel.turn_stopped_max_tokens",
        StopReason::MaxTurnRequests => "panel.turn_stopped_max_turn_requests",
        StopReason::Refusal => "panel.turn_stopped_refusal",
        StopReason::Other(other) => {
            return Some(knot_core::l10n::t_with("panel.turn_stopped_other",
                                                &[("reason", other)])
                                                .to_string());
        }
    };
    Some(knot_core::l10n::t(key).to_string())
}
