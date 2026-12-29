//! `resetContext`: a task that asks for a fresh conversation flags its
//! assignee on dispatch, never the caller, and waits for the assignee's task
//! in flight. Reading the task first withdraws it (#627).

use std::time::{Duration, SystemTime};

use knot_messaging::Message;

use super::*;
use crate::messaging::check_messages;

/// #331: a step that asks for a fresh conversation flags its assignee when
/// it is dispatched, and only then - the plan alone restarts nobody.
#[test]
fn a_reset_context_task_flags_its_assignee_on_dispatch() {
    let mut fx = fixture();
    let worker = fx.worker.to_string();
    body(&fx.plan(json!([{"id": "a", "goal": "Port it", "assignee": worker,
                          "resetContext": true}])));
    assert!(!fx.agents.agent(fx.worker).unwrap().awaits_fresh_context());

    body(&fx.dispatch("a"));

    assert!(fx.agents.agent(fx.worker).unwrap().awaits_fresh_context());
    assert!(fx.messages.latest_unread_id(fx.worker).is_some(),
            "the task waits in the inbox through the restart");
}

#[test]
fn a_task_without_reset_context_keeps_the_conversation() {
    let mut fx = fixture();
    let worker = fx.worker.to_string();
    body(&fx.plan(json!([{"id": "a", "goal": "Port it", "assignee": worker}])));

    body(&fx.dispatch("a"));

    assert!(!fx.agents.agent(fx.worker).unwrap().awaits_fresh_context());
}

/// The caller would restart itself out of the turn that dispatched it.
#[test]
fn a_reset_context_task_for_the_caller_is_refused() {
    let mut fx = fixture();
    let lead = fx.lead.to_string();
    body(&fx.plan(json!([{"id": "a", "goal": "Port it", "assignee": lead,
                          "resetContext": true}])));

    let result = fx.dispatch("a");

    assert_eq!(result.is_error, Some(true));
    assert!(!fx.agents.agent(fx.lead).unwrap().awaits_fresh_context());
    assert_eq!(body(&fx.status())["tasks"][0]["state"],
               "ready",
               "a refused dispatch leaves the task to dispatch again");
}

#[test]
fn reset_context_is_reported_on_the_task() {
    let mut fx = fixture();
    let worker = fx.worker.to_string();
    let plan = body(&fx.plan(json!([{"id": "a", "goal": "Port it", "assignee": worker,
                                     "resetContext": true},
                                    {"id": "b", "goal": "Test it", "assignee": worker}])));

    assert_eq!(plan["tasks"][0]["resetContext"], true);
    assert!(plan["tasks"][1].get("resetContext").is_none());
}

/// #384 review: an assignee idle in the middle of another task - waiting
/// on a reply - has read that task already, and a fresh conversation would
/// lose it. The reset is refused until that task is reported.
#[test]
fn a_reset_context_task_waits_for_the_assignees_task_in_flight() {
    let mut fx = fixture();
    let worker = fx.worker.to_string();
    body(&fx.plan(json!([{"id": "a", "goal": "Port it", "assignee": worker},
                         {"id": "b", "goal": "Review it", "assignee": worker,
                          "resetContext": true}])));
    body(&fx.dispatch("a"));

    let refused = fx.dispatch("b");
    assert_eq!(refused.is_error, Some(true));
    assert!(refused.content[0].text.contains("'a'"),
            "the refusal names the task in flight: {}",
            refused.content[0].text);
    assert!(!fx.agents.agent(fx.worker).unwrap().awaits_fresh_context());
    assert_eq!(body(&fx.status())["tasks"][1]["state"], "ready");

    body(&fx.complete("a", "done"));
    body(&fx.dispatch("b"));
    assert!(fx.agents.agent(fx.worker).unwrap().awaits_fresh_context());
}

/// A fixture whose worker has a `resetContext` task dispatched to it and not
/// yet read.
fn awaiting_reset() -> Fixture {
    let mut fx = fixture();
    let worker = fx.worker.to_string();
    body(&fx.plan(json!([{"id": "a", "goal": "Port it", "assignee": worker,
                          "resetContext": true}])));
    body(&fx.dispatch("a"));
    assert!(reset_pending(&fx));
    fx
}

fn reset_pending(fx: &Fixture) -> bool {
    fx.agents.agent(fx.worker).unwrap().awaits_fresh_context()
}

/// The worker calls `check-messages` with `options` beside its own id.
fn worker_checks(fx: &mut Fixture, mut options: serde_json::Value) {
    options["agentId"] = json!(fx.worker.to_string());
    body(&check_messages(&mut fx.agents, &mut fx.messages, &options));
}

/// #627: the worker took the task in the conversation it has, so the restart
/// would wipe the work rather than precede it.
#[test]
fn reading_the_task_withdraws_the_reset() {
    let mut fx = awaiting_reset();

    worker_checks(&mut fx, json!({}));

    assert!(!reset_pending(&fx));
    body(&fx.complete("a", "done"));
    assert!(!reset_pending(&fx), "nor does reporting it bring one back");
}

#[test]
fn a_check_that_marks_nothing_read_keeps_the_reset() {
    let mut fx = awaiting_reset();

    worker_checks(&mut fx, json!({"markAsRead": false}));

    assert!(reset_pending(&fx), "the task still waits in the inbox");
}

/// `since` leaves the task out, so the worker has not seen it.
#[test]
fn reading_another_message_keeps_the_reset() {
    let mut fx = awaiting_reset();
    let later = SystemTime::now() + Duration::from_secs(3600);
    let note = Message { timestamp: later,
                         ..Message::new(fx.lead, fx.worker, "unrelated") };
    let note_id = note.id;
    fx.messages.add(note);
    let since = time::OffsetDateTime::from(later - Duration::from_secs(1))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();

    worker_checks(&mut fx, json!({"since": since}));

    let unread = fx.messages.unread_for(fx.worker);
    assert!(unread.iter().all(|message| message.id != note_id),
            "the unrelated message was read");
    assert_eq!(unread.len(), 1, "the task was not");
    assert!(reset_pending(&fx));
}

/// Withdrawing one task's reset does not use up the next one's.
#[test]
fn a_later_reset_task_still_resets() {
    let mut fx = awaiting_reset();
    worker_checks(&mut fx, json!({}));
    body(&fx.complete("a", "done"));
    let worker = fx.worker.to_string();
    body(&fx.plan(json!([{"id": "b", "goal": "Review it", "assignee": worker,
                          "resetContext": true}])));

    body(&fx.dispatch("b"));
    // Lists the first task again, already read, and leaves the second unread.
    worker_checks(&mut fx, json!({"includeRead": true, "markAsRead": false}));

    assert!(reset_pending(&fx));
}
