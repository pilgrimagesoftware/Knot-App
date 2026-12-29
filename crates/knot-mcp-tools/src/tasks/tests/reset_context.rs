//! `resetContext`: a task that asks for a fresh conversation flags its
//! assignee on dispatch, never the caller, and waits for the assignee's task
//! in flight. Until the restart, `check-messages` holds the task back (#627).

use knot_messaging::Message;

use super::*;
use crate::consts;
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
fn worker_checks(fx: &mut Fixture, mut options: serde_json::Value) -> serde_json::Value {
    options["agentId"] = json!(fx.worker.to_string());
    body(&check_messages(&fx.agents, &mut fx.messages, &options))
}

fn contents(checked: &serde_json::Value) -> Vec<&str> {
    checked["messages"].as_array()
                       .unwrap()
                       .iter()
                       .map(|message| message["content"].as_str().unwrap())
                       .collect()
}

/// #627: whichever way the worker looks, the task stays out of sight and
/// unread, and it is told to end its turn. Anything else still comes through.
#[test]
fn a_task_waiting_for_a_reset_is_held_back_from_every_check() {
    for options in [json!({}),
                    json!({"markAsRead": false}),
                    json!({"includeRead": true})]
    {
        let mut fx = awaiting_reset();
        fx.messages
          .add(Message::new(fx.lead, fx.worker, "unrelated"));

        let seen = worker_checks(&mut fx, options.clone());

        assert_eq!(contents(&seen), ["unrelated"], "{options}");
        assert_eq!(seen["notice"], consts::TASK_HELD_NOTICE, "{options}");
        assert!(fx.messages
                  .unread_for(fx.worker)
                  .iter()
                  .any(|message| message.content == "Port it"),
                "{options}: the task is still waiting");
        assert!(reset_pending(&fx), "{options}");
    }
}

/// The restart releases the task: the new conversation is given it once.
#[test]
fn the_restart_delivers_the_held_task_once() {
    let mut fx = awaiting_reset();
    worker_checks(&mut fx, json!({}));

    fx.agents.restart(fx.worker).unwrap();

    let first = worker_checks(&mut fx, json!({}));
    assert_eq!(contents(&first), ["Port it"]);
    assert!(first.get("notice").is_none());
    assert_eq!(contents(&worker_checks(&mut fx, json!({}))), [""; 0]);
}

/// Restart Agent can keep the conversation, which is not the fresh one the
/// task is waiting for.
#[test]
fn a_restart_that_keeps_the_conversation_keeps_the_hold() {
    let mut fx = awaiting_reset();

    fx.agents.restart_keeping_conversation(fx.worker).unwrap();

    assert_eq!(contents(&worker_checks(&mut fx, json!({}))), [""; 0]);
    assert!(reset_pending(&fx), "the fresh restart is still to come");
}

#[test]
fn a_task_without_reset_context_is_never_held() {
    let mut fx = fixture();
    let worker = fx.worker.to_string();
    body(&fx.plan(json!([{"id": "a", "goal": "Port it", "assignee": worker}])));
    body(&fx.dispatch("a"));

    let seen = worker_checks(&mut fx, json!({}));

    assert_eq!(contents(&seen), ["Port it"]);
    assert!(seen.get("notice").is_none());
}
