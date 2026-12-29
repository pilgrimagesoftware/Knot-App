//! What a restart into a new conversation carries over, and when Knot's
//! own reset waits (#405).
//!
//! The fixture's agents launch nothing, so the handoff note is read where
//! the next connect would take it, `panel_handoffs`, not off a live turn.

use std::time::{Duration, SystemTime};

use gpui_kit::TestAppContext;
use knot_agents::AgentState;
use knot_messaging::Message;
use uuid::Uuid;

use super::shortcuts_tests::{Fixture, window_with_agents};
use crate::consts::FRESH_CONTEXT_REPLY_GRACE;

/// `sender` briefs `agent`, and `agent` reads it.
fn read_brief(fixture: &mut Fixture, sender: Uuid, agent: Uuid) {
    fixture.view.update(&mut fixture.window, |view, _| {
                    let mut messages = view.messages.lock();
                    messages.add(Message::new(sender, agent, "the brief"));
                    messages.mark_read(agent);
                });
}

#[gpui_kit::test]
fn a_new_conversation_gets_the_brief_back_and_a_note(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (sender, agent) = (fixture.agents[0], fixture.agents[1]);
    read_brief(&mut fixture, sender, agent);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.store
                        .lock()
                        .set_status_text(agent, "Fixing #405".into());
                    view.restart_agents(&[agent], false, cx);

                    assert_eq!(view.messages.lock().unread_count(agent),
                               1,
                               "the brief is back in the inbox, whole");
                    let note = view.panel_handoffs
                                   .get(&agent)
                                   .expect("the next connect has a note to send");
                    assert!(note.contains("Fixing #405"));
                    assert!(note.contains("check-messages"));
                });
}

#[gpui_kit::test]
fn keeping_the_conversation_hands_nothing_off(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (sender, agent) = (fixture.agents[0], fixture.agents[1]);
    read_brief(&mut fixture, sender, agent);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.restart_agents(&[agent], true, cx);

                    assert!(!view.panel_handoffs.contains_key(&agent));
                    assert_eq!(view.messages.lock().unread_count(agent),
                               0,
                               "the conversation that read it is still there");
                });
}

#[gpui_kit::test]
fn an_answered_brief_stays_read(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (sender, agent) = (fixture.agents[0], fixture.agents[1]);
    read_brief(&mut fixture, sender, agent);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.messages
                        .lock()
                        .add(Message::new(agent, sender, "done"));
                    view.restart_agents(&[agent], false, cx);

                    assert_eq!(view.messages.lock().unread_count(agent), 0);
                    assert!(!view.panel_handoffs.contains_key(&agent),
                            "no status and nothing owed: nothing to hand off");
                });
}

/// Item 1: Knot's own reset - a plan step's fresh context - waits while the
/// agent owes a reply, and goes ahead once it has answered.
#[gpui_kit::test]
fn a_fresh_context_waits_for_the_reply(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (sender, agent) = (fixture.agents[0], fixture.agents[1]);
    read_brief(&mut fixture, sender, agent);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.store
                        .lock()
                        .request_fresh_context(agent, Uuid::new_v4());
                    assert!(!view.restart_for_fresh_context(cx),
                            "a brief read and not answered holds the reset");

                    view.messages
                        .lock()
                        .add(Message::new(agent, sender, "done"));
                    assert!(view.restart_for_fresh_context(cx),
                            "answered, so the reset goes ahead");
                });
}

/// #405 review: a dispatched task's goal, finished with `complete-task`
/// and no message back, must not hold a later fresh-context restart.
#[gpui_kit::test]
fn a_completed_tasks_goal_does_not_hold_a_fresh_context(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    {
                        let mut messages = view.messages.lock();
                        let goal = Message::new(lead, agent, "the task's goal");
                        let goal_id = goal.id;
                        messages.add(goal);
                        messages.mark_task(goal_id);
                        messages.mark_read(agent);
                    }
                    view.store
                        .lock()
                        .request_fresh_context(agent, Uuid::new_v4());
                    assert!(view.restart_for_fresh_context(cx));
                });
}

/// A brief from an agent that has since been removed can never be answered,
/// so it holds nothing either.
#[gpui_kit::test]
fn a_brief_from_a_removed_agent_does_not_hold_a_fresh_context(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let agent = fixture.agents[1];
    let gone = Uuid::new_v4();
    read_brief(&mut fixture, gone, agent);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.store
                        .lock()
                        .request_fresh_context(agent, Uuid::new_v4());
                    assert!(view.restart_for_fresh_context(cx));
                });
}

/// The messages `to` has waiting, as (from, kind) pairs.
fn inbox(fixture: &mut Fixture, to: Uuid) -> Vec<(Uuid, knot_messaging::MessageKind)> {
    fixture.view.update(&mut fixture.window, |view, _| {
                    view.messages
                        .lock()
                        .unread_for(to)
                        .iter()
                        .map(|message| (message.from, message.kind))
                        .collect()
                })
}

/// #405 item 4: the sender of a brief the agent had not answered hears that
/// its conversation was reset - once, however many briefs it sent.
#[gpui_kit::test]
fn a_reset_tells_each_sender_once(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(3, cx);
    let (lead, other, agent) = (fixture.agents[0], fixture.agents[1], fixture.agents[2]);
    read_brief(&mut fixture, lead, agent);
    read_brief(&mut fixture, lead, agent);
    read_brief(&mut fixture, other, agent);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.restart_agents(&[agent], false, cx)
                });

    assert_eq!(inbox(&mut fixture, lead),
               vec![(agent, knot_messaging::MessageKind::Notice)],
               "one notice for two briefs");
    assert_eq!(inbox(&mut fixture, other),
               vec![(agent, knot_messaging::MessageKind::Notice)]);
}

/// Keeping the conversation keeps the brief in hand: nobody is told.
#[gpui_kit::test]
fn keeping_the_conversation_tells_nobody(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
    read_brief(&mut fixture, lead, agent);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.restart_agents(&[agent], true, cx)
                });

    assert!(inbox(&mut fixture, lead).is_empty());
}

/// The sender reads the notice and owes nothing for it, so its own
/// fresh-context restart is not held.
#[gpui_kit::test]
fn the_notice_holds_no_reset_of_the_sender(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
    read_brief(&mut fixture, lead, agent);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.restart_agents(&[agent], false, cx);
                    view.messages.lock().mark_read(lead);
                    view.store
                        .lock()
                        .request_fresh_context(lead, Uuid::new_v4());
                    assert!(view.restart_for_fresh_context(cx));
                });
}

/// `agent` reports to `lead`, reads a brief `lead` sent a second later (so the
/// report does not answer it), and is left in `state` with a fresh context
/// pending. Returns when it went idle, or now if it did not.
fn report_then_read(view: &mut super::WorkspaceWindow, lead: Uuid, agent: Uuid,
                    state: AgentState)
                    -> SystemTime {
    {
        let mut messages = view.messages.lock();
        messages.add(Message::new(lead, agent, "a PR link"));
        // Older than the brief: a report sent after it would settle it (#626).
        messages.add(Message { timestamp: SystemTime::now() - Duration::from_secs(1),
                               ..Message::new(agent, lead, "my report") });
        messages.mark_read(agent);
    }
    let mut store = view.store.lock();
    store.set_state(agent, AgentState::Running);
    store.request_fresh_context(agent, Uuid::new_v4());
    store.set_state(agent, state);
    store.agent(agent)
         .and_then(|agent| agent.idle_since)
         .unwrap_or_else(SystemTime::now)
}

/// #626, as observed in #618: `agent` reports after `lead`'s brief was sent
/// and only then reads it. The brief no longer holds the restart, so it goes
/// ahead without waiting out the grace. The new conversation still gets the
/// brief: the report may have crossed with it.
#[gpui_kit::test]
fn a_report_sent_before_reading_the_brief_does_not_hold_a_fresh_context(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    let read = SystemTime::now();
                    {
                        let mut messages = view.messages.lock();
                        messages.add(Message { timestamp: read - Duration::from_secs(300),
                                               ..Message::new(lead, agent, "a PR link") });
                        messages.add(Message { timestamp: read - Duration::from_secs(1),
                                               ..Message::new(agent, lead, "my report") });
                        messages.mark_read(agent);
                    }
                    view.store
                        .lock()
                        .request_fresh_context(agent, Uuid::new_v4());
                    assert!(view.restart_for_fresh_context_at(read, cx));
                    assert_eq!(view.messages.lock().unread_count(agent), 1);
                });
}

/// #618: with the brief reading as unanswered, the restart waited for a
/// reply, the inbox nudge waited for the restart, and nothing prompts an
/// idle agent: it stayed idle for hours. Past the grace the restart goes
/// ahead and hands the brief to the new conversation.
#[gpui_kit::test]
fn an_idle_agent_is_not_held_forever_by_an_unanswered_brief(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    let idle = report_then_read(view, lead, agent, AgentState::Idle);
                    assert!(!view.restart_for_fresh_context_at(idle, cx),
                            "just idle: the reply may still come");

                    assert!(view.restart_for_fresh_context_at(idle + FRESH_CONTEXT_REPLY_GRACE,
                                                              cx),
                            "idle past the grace with only the brief holding it: restart");
                    assert_eq!(view.messages.lock().unread_count(agent),
                               1,
                               "the new conversation gets the brief back");
                });
}

/// The grace counts idle time only: an agent mid-turn may still answer, so
/// the #405 hold stands however long the turn runs.
#[gpui_kit::test]
fn a_working_agent_is_still_held_past_the_grace(cx: &mut TestAppContext) {
    for state in [AgentState::Running, AgentState::Input] {
        let mut fixture = window_with_agents(2, cx);
        let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
        fixture.view.update(&mut fixture.window, |view, cx| {
                        let since = report_then_read(view, lead, agent, state);
                        assert!(!view.restart_for_fresh_context_at(since
                                                                   + Duration::from_hours(24),
                                                                   cx),
                                "{state:?}");
                    });
    }
}

/// #625: an agent in error cannot answer the brief it read, so the brief
/// does not hold its restart - at once, without waiting out the grace - and
/// the new conversation gets the brief back.
#[gpui_kit::test]
fn an_agent_in_error_is_not_held_by_an_unanswered_brief(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    let since = report_then_read(view, lead, agent, AgentState::Error);
                    assert!(view.restart_for_fresh_context_at(since, cx));
                    assert_eq!(view.messages.lock().unread_count(agent),
                               1,
                               "the new conversation gets the brief back");
                });
}

/// A reply inside the grace releases the restart at once, and the answered
/// brief stays read rather than being handed to the new conversation.
#[gpui_kit::test]
fn a_reply_within_the_grace_wins(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    let idle = report_then_read(view, lead, agent, AgentState::Idle);
                    view.messages
                        .lock()
                        .add(Message::new(agent, lead, "answered"));

                    assert!(view.restart_for_fresh_context_at(idle, cx));
                    assert_eq!(view.messages.lock().unread_count(agent), 0);
                });
}

/// #618 review: the user reading or answering the agent in its pane is the
/// reply #405 waits for, so activity inside the grace keeps the hold and the
/// grace counts again from the last activity.
#[gpui_kit::test]
fn user_activity_in_the_pane_keeps_the_hold(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    let idle = report_then_read(view, lead, agent, AgentState::Idle);
                    let touched = idle + FRESH_CONTEXT_REPLY_GRACE - Duration::from_secs(1);
                    view.note_user_activity_at(agent, touched);

                    assert!(!view.restart_for_fresh_context_at(idle + FRESH_CONTEXT_REPLY_GRACE,
                                                               cx),
                            "the user is in the pane");
                    assert!(view.restart_for_fresh_context_at(touched + FRESH_CONTEXT_REPLY_GRACE,
                                                              cx),
                            "untouched for the grace since: restart");
                });
}

/// #627: a restart that keeps the conversation leaves the agent idle with no
/// turn end to count the grace from. The brief it still owes must not hold the
/// fresh context for good: the task waiting for it would never be delivered.
#[gpui_kit::test]
fn an_agent_restarted_with_its_conversation_is_not_held_forever(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(2, cx);
    let (lead, agent) = (fixture.agents[0], fixture.agents[1]);
    read_brief(&mut fixture, lead, agent);
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.restart_agents(&[agent], true, cx);
                    let task = Message::new(lead, agent, "the task's goal");
                    let (task_id, sent) = (task.id, task.timestamp);
                    {
                        let mut messages = view.messages.lock();
                        messages.add(task);
                        messages.mark_task(task_id);
                    }
                    view.store.lock().request_fresh_context(agent, task_id);

                    assert!(!view.restart_for_fresh_context_at(sent, cx),
                            "the reply may still come");
                    assert!(view.restart_for_fresh_context_at(sent + FRESH_CONTEXT_REPLY_GRACE,
                                                              cx));
                    assert_eq!(view.messages.lock().unread_count(agent),
                               2,
                               "the new conversation gets the brief and the task");
                });
}
