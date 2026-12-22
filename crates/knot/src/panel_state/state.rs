//! The folded state itself: what one ACP session's panel holds, and the
//! questions and edits the UI puts to it - the prompt it just sent, whether
//! auto-scroll is on, which tool calls are open.
//!
//! How the session's event stream changes it is `super::fold`.

use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::time::SystemTime;

use knot_acp::ConfigOption;
use knot_acp::PermissionRequest;
use knot_acp::SessionEndCause;
use knot_processes::ShellRunState;
use uuid::Uuid;

use super::message::PanelMessage;
use super::message::ShellCard;
use super::message::ToolCallCard;
use super::turn_progress::TurnTally;

/// Folded state for one ACP session, per `acp-panel-ui`'s streaming
/// message and permission-prompt requirements.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelState {
    /// The agent-reported context-window token usage, if the ACP adapter
    /// supports `usage_update` notifications.
    pub context_usage:              Option<(u64, u64)>,
    pub messages:                   Vec<PanelMessage>,
    /// When each entry in [`Self::messages`] happened, one-to-one by index.
    /// Only [`Self::push_message`] may grow either `Vec`, so they never drift
    /// apart. `None` for a replayed entry whose time is not known: shown
    /// without one rather than with the moment it was replayed (#220).
    pub sent_at:                    Vec<Option<SystemTime>>,
    /// When the entries happened, kept across a restored session - see
    /// [`super::EntryTimes`].
    pub times:                      super::EntryTimes,
    /// What the agent is waiting on the user for - a permission request or
    /// a question card - set by `session/request_permission` and
    /// `elicitation/create`. Sending further prompts SHALL be blocked while
    /// this is set (enforced by the caller that owns the `AcpSession`, not
    /// this pure state).
    pub pending_input:              Option<super::PendingInput>,
    /// Requests that arrived while [`Self::pending_input`] was still
    /// awaiting an answer, oldest first.
    pub queued_inputs:              VecDeque<super::PendingInput>,
    /// Set once the session ends (normally or on error); `None` while live.
    pub ended:                      Option<SessionEndCause>,
    /// True from the user's prompt until the matching `TurnEnd`, per the
    /// response action bar design's "renders once streaming has ended"
    /// decision - the last message's action bar (copy needs stable text)
    /// and its track toggle are mutually exclusive on this flag.
    pub turn_active:                bool,
    /// When the running turn began - the prompt that started it (#35).
    pub turn_started_at:            Option<SystemTime>,
    /// When the last turn ended, normally or on an error: the session's
    /// latest activity, which a scheduled run reads (#553).
    pub turn_ended_at:              Option<SystemTime>,
    /// What the running turn has sent and received, for its token count
    /// (#35, #531).
    pub(super) turn_tally:          TurnTally,
    /// The usage limit the last turn ended on, if it ended on one (#318):
    /// the agent shows "Session limit" until the user sends again. Set by
    /// [`Self::push_error`], cleared by the next prompt.
    pub session_limit:              Option<knot_agents::SessionLimit>,
    /// When [`Self::session_limit`] lifts, if its reset time could be read
    /// (#368). Set and cleared with it, so the two never disagree.
    pub session_limit_lifts_at:     Option<std::time::SystemTime>,
    /// Whether the in-flight response should auto-scroll to follow new
    /// content, per the track toggle's per-response scope (design decision
    /// "Track toggle scope"). Reset to `true` at the start of each turn.
    pub tracking:                   bool,
    /// The agent's declared Session Config Options (permission mode,
    /// model, reasoning effort, ...), per ACP's stabilized mechanism -
    /// seeded from `session/new`/`session/load` and replaced wholesale on
    /// a `config_option_update` push or a `session/set_config_option`
    /// response.
    pub config_options:             Vec<ConfigOption>,
    /// The user's explicit open/closed choice per tool-call id, and only
    /// those choices - a card the user has never touched has no entry and
    /// follows `is_collapsed`'s default. Storing overrides rather than a
    /// collapsed flag per card is what makes the choice outlive the
    /// automatic behaviour (design decision "Collapsed-ness is computed,
    /// and only the user's overrides are stored"): the entry does not care
    /// that the call's status later changed, so a card opened while running
    /// does not slam shut on completion.
    pub(super) tool_call_collapsed: HashMap<String, bool>,
    /// The runs the user has opened in compact mode, keyed by the id of
    /// the run's first tool call. Only the opened ones are stored, for the
    /// same reason `tool_call_collapsed` stores only overrides: a run the
    /// user has never touched follows the mode's default, and a run that
    /// grows another call afterwards does not forget it was opened.
    tool_run_expanded:              HashSet<String>,
    /// The overrides in `tool_call_collapsed` that Collapse All Tool Calls
    /// set rather than the user's own toggle. Kept apart because a failure
    /// has to stay visible (`collapsed-tool-call-summary`, "Failures stay
    /// visible"): a call collapse-all closed while it ran reopens if it
    /// fails, where one the user closed stays closed.
    pub(super) collapsed_by_all:    HashSet<String>,
    /// The context summaries the user has opened, by message index. See
    /// `context_summary`.
    pub(super) summaries_expanded:  HashSet<usize>,
    /// Pull request URLs seen in this session's tool-call text, canonical
    /// and de-duplicated, waiting to be drained by the window that owns the
    /// agent store.
    ///
    /// Buffered here rather than recorded here because this state is pure -
    /// it knows nothing of which agent it belongs to, and nothing of the
    /// store. The window drains it beside `take_dirty`, which is the poll
    /// that already runs whenever this state has changed.
    pull_request_urls:              Vec<String>,
    /// Subagent updates waiting for the delegation card they belong to,
    /// with that card's id, in arrival order. See `subagent`.
    pub(super) subagent_orphans:    Vec<(String, super::message::SubagentItem)>,
    /// The pinned messages' indices, most recently pinned first. See `pins`.
    pub(super) pins:                Vec<usize>,
    /// The running turn's prompt and the draft it came from, while it can
    /// still be recalled. See `recall`.
    pub(super) recall_draft:        Option<(usize, super::PromptDraft)>,
    /// The recalled prompts' indices. See `recall`.
    pub(super) recalled:            Vec<usize>,
}

impl PanelState {
    pub fn new() -> Self {
        Self::default()
    }

    /// A restored session's state: entries folded in are its replayed
    /// history until the first live prompt, which gives them the times in
    /// `log` - see [`super::EntryTimes`].
    pub fn restoring(log: Vec<super::TimedEntry>) -> Self {
        Self { times: super::EntryTimes::restoring(log),
               ..Self::default() }
    }

    /// Take the pull request URLs seen since the last call.
    ///
    /// Drained rather than read so the window records each sighting once,
    /// however often it polls. Recording is idempotent per agent anyway, so a
    /// URL handed over twice costs nothing - this just keeps the buffer from
    /// growing for the life of the session.
    pub fn take_pull_request_urls(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pull_request_urls)
    }

    /// Note any pull request URLs in `text`, ignoring ones already buffered.
    ///
    /// A tool-call update replaces a card's content wholesale, so the same
    /// text is folded in more than once; without the check the buffer would
    /// grow with every re-render of a card that happens to mention one.
    pub(super) fn note_pull_request_urls(&mut self, text: &str) {
        for url in knot_core::pull_request_url::scan_pull_request_urls(text) {
            let url = url.to_string();
            if !self.pull_request_urls.contains(&url) {
                self.pull_request_urls.push(url);
            }
        }
    }

    /// Resolves the most useful human-readable name for a permission request.
    pub fn display_name(&self, request: &PermissionRequest) -> String {
        request.tool_call_title
               .as_deref()
               .filter(|title| !title.is_empty())
               .or_else(|| {
                   self.tool_call(&request.tool_call_id)
                       .map(|card| card.title.as_str())
                       .filter(|title| !title.is_empty())
               })
               .or_else(|| {
                   self.tool_call(&request.tool_call_id)
                       .map(|card| card.kind.as_str())
                       .filter(|kind| !kind.is_empty())
               })
               .unwrap_or(&request.tool_call_id)
               .to_owned()
    }

    /// Records a prompt the user just sent, so it shows in the
    /// conversation - the ACP stream itself never echoes it back. Starts a
    /// new turn: the next response tracks by default until the user
    /// scrolls away or the turn ends.
    pub fn push_user_message(&mut self, text: String) {
        self.push_prompt(text, true);
    }

    /// Records a prompt the agent took into the turn it is already running
    /// (#26). Unlike [`Self::push_prompt`] it starts nothing: the turn's
    /// start time, its streamed-text count and whether the reader follows
    /// all belong to the turn, which goes on.
    pub fn push_steered_prompt(&mut self, text: String) {
        self.push_message(PanelMessage::User(text));
    }

    /// Records a prompt and starts its turn, like
    /// [`Self::push_user_message`], with `follow` deciding whether the
    /// response tracks. A prompt Knot sent of its own accord passes whether
    /// the reader was at the tail, so it does not pull someone reading back
    /// through the history to the bottom (#246).
    pub fn push_prompt(&mut self, text: String, follow: bool) {
        // The first live prompt ends a restored session's replay, so the
        // replayed entries can take their logged times now.
        self.times.go_live(&self.messages, &mut self.sent_at);
        // Every way a turn ends releases what it held; this keeps a held
        // report from crossing into the new turn even if a future one does
        // not.
        self.release_subagent_orphans();
        self.push_message(PanelMessage::User(text));
        self.turn_active = true;
        self.turn_started_at = Some(SystemTime::now());
        self.turn_tally = TurnTally::starting_at(self.context_usage.map(|(used, _)| used));
        // A new turn tries again; if the limit still holds, its error sets
        // this back.
        self.session_limit = None;
        self.session_limit_lifts_at = None;
        self.tracking = follow;
    }

    /// Records a line Knot adds to the conversation about it rather than
    /// in it - what Autopilot did with a turn, say. Not a turn: it leaves
    /// `turn_active` and `tracking` alone.
    pub fn push_notice(&mut self, text: String) {
        self.push_message(PanelMessage::Notice(text));
    }

    /// The agent's reply to the latest prompt: the last assistant message
    /// after it. `None` when the turn left no text to read - only tool
    /// calls - or ended in an error, which is the session failing rather
    /// than the agent answering.
    pub fn last_reply(&self) -> Option<&str> {
        let turn = self.messages
                       .iter()
                       .rev()
                       .take_while(|message| !matches!(message, PanelMessage::User(_)));
        let mut reply = None;
        for message in turn {
            match message {
                PanelMessage::Error(_) => return None,
                PanelMessage::Assistant(text) if reply.is_none() => reply = Some(text.as_str()),
                PanelMessage::User(_)
                | PanelMessage::Assistant(_)
                | PanelMessage::ToolCall(_)
                | PanelMessage::Shell(_)
                | PanelMessage::Notice(_)
                | PanelMessage::ContextSummary(_) => {}
            }
        }
        reply
    }

    /// Records a failure the agent reported instead of a turn - a prompt
    /// the adapter answered with a JSON-RPC error, say. Ends the turn:
    /// the error response *is* the turn's outcome, no `TurnEnd` follows
    /// it, and leaving `turn_active` set would lock the composer out of
    /// sending anything else for the rest of the session.
    ///
    /// An error that reports a usage limit is kept as
    /// [`Self::session_limit`], which is what turns the agent's dot red.
    pub fn push_error(&mut self, text: String) {
        self.session_limit = knot_agents::SessionLimit::from_error(&text);
        self.session_limit_lifts_at =
            self.session_limit
                .as_ref()
                .and_then(|limit| limit.lifts_at(std::time::SystemTime::now()));
        self.push_message(PanelMessage::Error(text));
        self.turn_active = false;
        self.turn_ended_at = Some(SystemTime::now());
        // The turn is over, so a subagent report still waiting for its card
        // belongs to this turn's conversation, not the next one's.
        self.release_subagent_orphans();
    }

    /// Whether a prompt to this session waits for its usage limit to lift
    /// rather than going now (#368): a limit stands and `now` is before the
    /// time it lifts. A limit whose reset time could not be read holds until
    /// the user sends a prompt anyway - a time it is not sure of is no time
    /// to send at.
    pub fn held_by_session_limit(&self, now: std::time::SystemTime) -> bool {
        self.session_limit.is_some() && self.session_limit_lifts_at.is_none_or(|lifts| now < lifts)
    }

    /// Records a `!` command the user just submitted, per
    /// `panel-shell-passthrough`.
    ///
    /// Deliberately does *not* touch `turn_active` or `tracking` the way
    /// `push_user_message` does: a shell command is not a turn. Running one
    /// while the agent is answering must leave that answer exactly as it
    /// was, and running one while the agent is idle must not make the panel
    /// think a turn has begun.
    pub fn push_shell_command(&mut self, card: ShellCard) {
        self.push_message(PanelMessage::Shell(card));
    }

    /// Appends a message and stamps it with the moment it was recorded.
    /// The only way `messages` may grow, so [`Self::sent_at`] never falls
    /// out of step with it.
    pub(super) fn push_message(&mut self, message: PanelMessage) {
        let at = self.times.stamp(&message);
        self.messages.push(message);
        self.sent_at.push(at);
    }

    /// Updates the card for `id` with the run's latest state, reporting
    /// whether the card was found.
    ///
    /// A missing card is not an error: the conversation can be cleared out
    /// from under a run that is still going, and the run has no way to know.
    pub fn update_shell_command(&mut self, id: Uuid, run: ShellRunState) -> bool {
        let Some(card) = self.shell_card_mut(id)
        else {
            return false;
        };

        card.absorb(run);
        true
    }

    /// The card for `id`, if the conversation still holds it.
    ///
    /// Only the tests ask this: production reaches a card through
    /// `update_shell_command` or the pending list, which is what keeps the
    /// promotion rule in one place.
    #[cfg(test)]
    pub fn shell_card(&self, id: Uuid) -> Option<&ShellCard> {
        self.messages.iter().find_map(|message| match message {
                                PanelMessage::Shell(card) if card.id == id => Some(card),
                                _ => None,
                            })
    }

    pub(super) fn shell_card_mut(&mut self, id: Uuid) -> Option<&mut ShellCard> {
        self.messages.iter_mut().find_map(|message| match message {
                                    PanelMessage::Shell(card) if card.id == id => Some(card),
                                    _ => None,
                                })
    }

    /// Drops one card's pending result so no later prompt carries it.
    pub fn discard_shell_result(&mut self, id: Uuid) {
        if let Some(card) = self.shell_card_mut(id) {
            card.discard();
        }
    }

    /// The cards, in submission order, whose results are waiting for a
    /// prompt.
    pub fn pending_shell_results(&self) -> Vec<&ShellCard> {
        self.messages
            .iter()
            .filter_map(|message| match message {
                PanelMessage::Shell(card) if card.is_pending() => Some(card),
                _ => None,
            })
            .collect()
    }

    /// Marks every pending result as delivered, which is what sending a
    /// prompt that carried them means.
    pub fn mark_shell_results_shared(&mut self) {
        for message in &mut self.messages {
            if let PanelMessage::Shell(card) = message
               && card.is_pending()
            {
                card.mark_shared();
            }
        }
    }

    /// Turns off auto-scroll for the in-flight response, per the track
    /// toggle's "detect user-initiated scroll away from bottom" scenario.
    pub fn clear_tracking(&mut self) {
        self.tracking = false;
    }

    /// Toggles auto-scroll for the in-flight response.
    pub fn toggle_tracking(&mut self) {
        self.tracking = !self.tracking;
    }

    /// Sets auto-scroll directly - jumping to the end of the conversation
    /// resumes following it, rather than flipping whatever it was.
    pub fn set_tracking(&mut self, tracking: bool) {
        self.tracking = tracking;
    }

    /// Whether `card` renders collapsed: the user's choice if they have
    /// made one, otherwise the default - collapsed once the call has
    /// succeeded, expanded while it runs and expanded if it failed (the
    /// failure output is what the user is reading the conversation for).
    pub fn is_collapsed(&self, card: &ToolCallCard) -> bool {
        self.tool_call_collapsed
            .get(&card.id)
            .copied()
            .unwrap_or_else(|| card.succeeded())
    }

    /// Records the user opening or closing one tool call, flipping
    /// whichever state it currently renders in. Unknown ids are ignored:
    /// the override is only meaningful against a card that exists.
    pub fn toggle_tool_call(&mut self, id: &str) {
        let Some(collapsed) = self.tool_call(id).map(|card| self.is_collapsed(card))
        else {
            return;
        };
        // The user's choice now, not collapse-all's: a later failure leaves it.
        self.collapsed_by_all.remove(id);
        self.tool_call_collapsed.insert(id.to_string(), !collapsed);
    }

    /// Puts every tool call back to its collapsed form (#488,
    /// `collapsed-tool-call-summary`, "Collapsing every tool call at once"):
    /// each summary run the user opened returns to its line, and each card
    /// drawn open - by the user, or by default because it is running or
    /// failed - collapses, nested subagent cards included.
    ///
    /// Only the user's open/closed choices change, as recorded overrides; the
    /// conversation itself does not. A card that arrives afterwards follows
    /// its own default, and each card or run can be opened again by hand.
    pub fn collapse_all_tool_calls(&mut self) {
        self.tool_run_expanded.clear();
        let mut open = Vec::new();
        for message in &self.messages {
            if let PanelMessage::ToolCall(card) = message {
                self.collect_open_cards(card, &mut open);
            }
        }
        for id in open {
            self.tool_call_collapsed.insert(id.clone(), true);
            self.collapsed_by_all.insert(id);
        }
    }

    /// A call that has just failed: drops a collapse-all override, so the
    /// card follows its default and opens. The user's own choice stays.
    pub(super) fn failure_reopens(&mut self, id: &str) {
        if self.collapsed_by_all.remove(id) {
            self.tool_call_collapsed.remove(id);
        }
    }

    /// The ids of `card` and the cards nested under it that draw open.
    fn collect_open_cards(&self, card: &ToolCallCard, open: &mut Vec<String>) {
        if !self.is_collapsed(card) {
            open.push(card.id.clone());
        }
        for child in card.subagent_tool_calls() {
            self.collect_open_cards(child, open);
        }
    }

    /// Whether the run headed by `head_id` is drawn as its individual
    /// cards despite compact mode - the inspection path the spec requires
    /// compact rendering to keep.
    pub fn is_tool_run_expanded(&self, head_id: &str) -> bool {
        self.tool_run_expanded.contains(head_id)
    }

    /// Opens or closes one run in compact mode.
    pub fn toggle_tool_run(&mut self, head_id: String) {
        if !self.tool_run_expanded.remove(&head_id) {
            self.tool_run_expanded.insert(head_id);
        }
    }
}
