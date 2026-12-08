//! The ACP status mapping. Covers `activity-detection`'s "ACP updates drive
//! status for Panel-mode agents" and the message source
//! `desktop-notifications` names, at the level that does not need a window: a
//! `PanelState` in, a status and an attention message out.

use knot_acp::PermissionRequest;
use knot_agents::AgentState;

use super::{acp_status, turn_ended};
use crate::panel_state::PanelState;

fn permission(title: Option<&str>) -> PermissionRequest {
    PermissionRequest { rpc_id:          serde_json::json!(1),
                        tool_call_id:    "call-1".to_string(),
                        tool_call_title: title.map(str::to_owned),
                        tool_kind:       None,
                        raw_input:       None,
                        options:         Vec::new(), }
}

#[test]
fn a_pending_permission_is_awaiting_input_and_carries_its_title() {
    let mut state = PanelState::default();
    state.pending_input = Some(crate::panel_state::PendingInput::Permission(permission(Some("Allow writing to src/main.rs?"))));

    assert_eq!(acp_status(&state),
               (AgentState::Input, Some("Allow writing to src/main.rs?".to_string())));
}

/// A question card is Awaiting input too, with the question itself as what
/// the sidebar and the notification say (#430).
#[test]
fn a_pending_question_is_awaiting_input_and_carries_the_question() {
    let mut state = PanelState::default();
    state.turn_active = true;
    state.pending_input = Some(knot_acp::QuestionRequest { rpc_id:       serde_json::json!(7),
                                session_id:   "sess-1".to_owned(),
                                tool_call_id: None,
                                message:      "Please answer the following questions.".to_owned(),
                                fields:       vec![knot_acp::FormField { key:         "question_0".to_owned(),
                                                                         title:       Some("Color".to_owned()),
                                                                         description: Some("Which color?".to_owned()),
                                                                         required:    false,
                                                                         kind:        knot_acp::FieldKind::Boolean { default: None }, }], }.into());

    assert_eq!(acp_status(&state),
               (AgentState::Input, Some("Which color?".to_string())));
}

#[test]
fn a_pending_permission_wins_over_an_active_turn() {
    // The permission arrives mid-turn, so both flags are set. Awaiting input
    // is the one the user needs to see - `activity-detection`'s "Permission
    // request during a turn".
    let mut state = PanelState::default();
    state.pending_input =
        Some(crate::panel_state::PendingInput::Permission(permission(Some("Grant access?"))));
    state.turn_active = true;

    assert_eq!(acp_status(&state).0, AgentState::Input);
}

#[test]
fn a_permission_without_a_title_carries_no_message() {
    // The notification falls back to its default body rather than inventing
    // one - `desktop-notifications`' "Notification uses default body without
    // a message".
    let mut state = PanelState::default();
    state.pending_input = Some(crate::panel_state::PendingInput::Permission(permission(None)));

    assert_eq!(acp_status(&state), (AgentState::Input, None));
}

#[test]
fn an_active_turn_is_working() {
    let mut state = PanelState::default();
    state.turn_active = true;

    assert_eq!(acp_status(&state), (AgentState::Running, None));
}

#[test]
fn a_finished_turn_with_nothing_pending_is_idle() {
    // What makes the turn's end a delivery opportunity: Idle is the status
    // that routes through `mark_idle`, which is what emits `CheckMessages`.
    assert_eq!(acp_status(&PanelState::default()), (AgentState::Idle, None));
}

#[test]
fn the_status_is_a_level_that_repeats_unchanged() {
    // The property the caller's "differs from the store" gate depends on:
    // reading the same state twice gives the same answer, so a permission
    // request pending across many ticks is one edge, not many. Without the
    // gate this would be one notification per poll.
    let mut state = PanelState::default();
    state.pending_input =
        Some(crate::panel_state::PendingInput::Permission(permission(Some("Grant access?"))));

    assert_eq!(acp_status(&state), acp_status(&state));
}

// The level-to-edge gate. What these cover is the tick *sequence*: the
// tracker emits an `AwaitingInput` effect for every `Input` it is handed, so
// a permission request that stays pending must be reported once, not once per
// poll - `desktop-notifications`' "A still-pending permission request is not
// re-notified".
//
// `current` is the window's record of what it last reported, never the agent
// store. The store is written by the tracker's sink a channel hop later, so
// it lags; the last test here is the one that pins that distinction.

use std::collections::BTreeMap;

use uuid::Uuid;

use super::transitions;

fn awaiting(id: Uuid) -> (Uuid, (AgentState, Option<String>)) {
    (id, (AgentState::Input, Some("Grant access?".to_string())))
}

#[test]
fn a_status_already_reported_is_not_reported_again() {
    let id = Uuid::new_v4();
    let reported = BTreeMap::from([(id, AgentState::Input)]);

    assert!(transitions(vec![awaiting(id)], |id| reported.get(&id).copied()).is_empty());
}

#[test]
fn a_changed_status_is_reported_with_its_message() {
    let id = Uuid::new_v4();
    let reported = BTreeMap::from([(id, AgentState::Running)]);

    assert_eq!(transitions(vec![awaiting(id)], |id| reported.get(&id).copied()),
               vec![awaiting(id)]);
}

#[test]
fn one_pending_permission_across_many_ticks_reports_once() {
    let id = Uuid::new_v4();
    let mut last_reported = BTreeMap::from([(id, AgentState::Running)]);
    let mut reports = 0;

    for _ in 0..30 {
        // Every tick reads the same level from the panel.
        let moved = transitions(vec![awaiting(id)], |id| last_reported.get(&id).copied());
        reports += moved.len();
        for (id, (state, _)) in moved {
            last_reported.insert(id, state);
        }
    }

    assert_eq!(reports, 1);
}

#[test]
fn a_store_write_that_has_not_landed_does_not_cause_a_second_report() {
    // The failure this gate exists to prevent. The tracker's sink writes the
    // store on its own task, so the tick after a report can still see the old
    // status there. Deduping against the store would report the same pending
    // permission again and raise a second notification for one prompt;
    // deduping against what was last reported does not.
    let id = Uuid::new_v4();
    let store_still_says = BTreeMap::from([(id, AgentState::Running)]);
    let last_reported = BTreeMap::from([(id, AgentState::Input)]);

    assert_eq!(transitions(vec![awaiting(id)], |id| store_still_says.get(&id).copied()).len(),
               1,
               "deduping against the lagging store reports twice - the bug");
    assert!(transitions(vec![awaiting(id)], |id| last_reported.get(&id).copied()).is_empty());
}

#[test]
fn an_agent_never_reported_before_is_reported() {
    // No record means nothing has been handed to its tracker yet, so the
    // first status it produces is a transition - the tick a panel session
    // first becomes ready.
    let none: BTreeMap<Uuid, AgentState> = BTreeMap::new();
    let id = Uuid::new_v4();

    assert_eq!(transitions(vec![awaiting(id)], |id| none.get(&id).copied()),
               vec![awaiting(id)]);
}

/// Autopilot reads a Panel-mode reply only when a turn actually finished.
#[test]
fn only_a_turn_that_stops_on_its_own_has_ended() {
    assert!(turn_ended(Some(AgentState::Running), AgentState::Idle));
    // A permission request is the agent asking, not the turn ending.
    assert!(!turn_ended(Some(AgentState::Running), AgentState::Input));
    // A session's first status has no turn behind it.
    assert!(!turn_ended(None, AgentState::Idle));
    assert!(!turn_ended(Some(AgentState::Input), AgentState::Idle));
    assert!(!turn_ended(Some(AgentState::Idle), AgentState::Running));
}

/// #344: a Panel agent waiting on a permission says which, on its cell.
#[test]
fn a_pending_permission_reason_names_the_tool_call() {
    let reason = super::permission_reason("Run cargo test");

    assert!(reason.contains("Run cargo test") && !reason.contains("%{"),
            "the title survives substitution: {reason}");
}

const LIMIT_ERROR: &str = "The agent could not answer: acp error response (code -32603): \
                           Internal error: You've hit your session limit · resets 5:20pm \
                           (America/Los_Angeles)";

/// #318: a turn stopped by a usage limit reports Error - the dot goes red -
/// until the user sends again.
#[test]
fn a_turn_stopped_by_a_session_limit_is_an_error_until_the_next_prompt() {
    let mut state = PanelState::new();
    state.push_user_message("hi".to_string());
    state.push_error(LIMIT_ERROR.to_string());

    assert_eq!(acp_status(&state), (AgentState::Error, None));
    assert_eq!(state.session_limit
                    .as_ref()
                    .and_then(|limit| limit.resets.as_deref()),
               Some("5:20pm (America/Los_Angeles)"));

    state.push_user_message("try again".to_string());
    assert_eq!(acp_status(&state), (AgentState::Running, None));
    assert_eq!(state.session_limit, None);
}

/// Any other failed turn leaves the agent idle, as before.
#[test]
fn any_other_failed_turn_is_idle() {
    let mut state = PanelState::new();
    state.push_user_message("hi".to_string());
    state.push_error("The agent could not answer: quota exhausted".to_string());

    assert_eq!(acp_status(&state), (AgentState::Idle, None));
}

/// A permission the agent is waiting on still wins: it is what the user
/// can act on.
#[test]
fn a_pending_permission_wins_over_a_session_limit() {
    let mut state = PanelState::new();
    state.push_error(LIMIT_ERROR.to_string());
    state.pending_input = Some(crate::panel_state::PendingInput::Permission(permission(None)));

    assert_eq!(acp_status(&state).0, AgentState::Input);
}
