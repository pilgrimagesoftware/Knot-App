//! When a fresh-context restart may run (#331).

use std::time::{Duration, SystemTime};

use knot_agents::{AgentState, AgentStore, CreateOptions};
use uuid::Uuid;

use super::{ReplyClock, held_for_reply, ready_for_fresh_context, reply_overdue};
use crate::consts::FRESH_CONTEXT_REPLY_GRACE;

#[test]
fn only_a_requested_agent_with_no_turn_under_way_is_restarted() {
    for (state, requested, expected) in [(AgentState::Idle, true, true),
                                         (AgentState::Error, true, true),
                                         (AgentState::Running, true, false),
                                         (AgentState::Input, true, false),
                                         (AgentState::Idle, false, false)]
    {
        let mut store = AgentStore::new();
        let id = store.create("/tmp/a", CreateOptions::default());
        store.set_state(id, state);
        if requested {
            store.request_fresh_context(id, Uuid::new_v4());
        }

        assert_eq!(ready_for_fresh_context(store.agent(id).unwrap()),
                   expected,
                   "{state:?}, requested: {requested}");
    }
}

/// The restart is what clears the request, so it runs once.
#[test]
fn a_fresh_restart_clears_the_request() {
    let mut store = AgentStore::new();
    let id = store.create("/tmp/a", CreateOptions::default());
    store.request_fresh_context(id, Uuid::new_v4());

    store.restart(id).unwrap();

    assert!(!ready_for_fresh_context(store.agent(id).unwrap()));
}

/// An agent in `state`, idle since `idle_since`.
fn agent(state: AgentState, idle_since: Option<SystemTime>) -> knot_agents::Agent {
    let mut store = AgentStore::new();
    let id = store.create("/tmp/a", CreateOptions::default());
    let mut agent = store.agent(id).unwrap().clone();
    agent.state = state;
    agent.idle_since = idle_since;
    agent
}

/// A clock reading `now` with no request sent and the pane untouched.
fn untouched(now: SystemTime) -> ReplyClock {
    ReplyClock { requested_at: None,
                 last_user_activity: None,
                 now }
}

/// #618: the grace is counted from the end of the last turn, inclusive, and
/// only while idle.
#[test]
fn a_reply_is_overdue_only_after_the_grace_while_idle() {
    let since = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let at = |after| since + after;

    assert!(!reply_overdue_untouched(&agent(AgentState::Idle, Some(since)),
                                     at(FRESH_CONTEXT_REPLY_GRACE) - Duration::from_secs(1)));
    assert!(reply_overdue_untouched(&agent(AgentState::Idle, Some(since)),
                                    at(FRESH_CONTEXT_REPLY_GRACE)));
    for state in [AgentState::Running, AgentState::Input, AgentState::Error] {
        assert!(!reply_overdue_untouched(&agent(state, Some(since)),
                                         at(FRESH_CONTEXT_REPLY_GRACE)),
                "{state:?}");
    }
    assert!(!reply_overdue_untouched(&agent(AgentState::Idle, None),
                                     at(FRESH_CONTEXT_REPLY_GRACE)),
            "no recorded turn end: nothing to count from");
    assert!(!reply_overdue_untouched(&agent(AgentState::Idle, Some(since)),
                                     since - Duration::from_secs(1)),
            "a clock that went back counts as no time at all");
}

/// #618 review: the grace counts from the user's last activity in the pane
/// when that is later than the turn's end, so a user answering the agent
/// keeps the #405 hold.
#[test]
fn user_activity_restarts_the_grace() {
    let since = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let idle = agent(AgentState::Idle, Some(since));
    let touched = since + FRESH_CONTEXT_REPLY_GRACE - Duration::from_secs(1);

    assert!(!reply_overdue(&idle,
                           ReplyClock { last_user_activity: Some(touched),
                                        ..untouched(since + FRESH_CONTEXT_REPLY_GRACE) }));
    assert!(reply_overdue(&idle,
                          ReplyClock { last_user_activity: Some(touched),
                                       ..untouched(touched + FRESH_CONTEXT_REPLY_GRACE) }));
    assert!(reply_overdue(&idle,
                          ReplyClock { last_user_activity: Some(since
                                                                - Duration::from_secs(60)),
                                       ..untouched(since + FRESH_CONTEXT_REPLY_GRACE) }),
            "activity before the turn ended does not extend it");
}

fn reply_overdue_untouched(agent: &knot_agents::Agent, now: SystemTime) -> bool {
    reply_overdue(agent, untouched(now))
}

/// #625: an agent in error cannot answer, so an owed reply never holds its
/// restart - not even before the grace. Every other state keeps the #405
/// hold until the grace has passed.
#[test]
fn an_owed_reply_holds_every_state_but_error() {
    let since = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);

    assert!(!held_for_reply(&agent(AgentState::Error, Some(since)),
                            untouched(since),
                            || true));
    assert!(!held_for_reply(&agent(AgentState::Error, None), untouched(since), || {
                panic!("an agent in error is not asked whether it owes a reply")
            }));
    for state in [AgentState::Idle, AgentState::Running, AgentState::Input] {
        assert!(held_for_reply(&agent(state, Some(since)), untouched(since), || true),
                "{state:?}");
        assert!(!held_for_reply(&agent(state, Some(since)), untouched(since), || false),
                "{state:?}: nothing owed");
    }
    assert!(!held_for_reply(&agent(AgentState::Idle, Some(since)),
                            untouched(since + FRESH_CONTEXT_REPLY_GRACE),
                            || true),
            "idle past the grace (#618)");
}

/// #627: restarted with its conversation kept, an agent is idle with no turn
/// end recorded. The grace counts from the task that asked for the restart, or
/// from the user's later activity, so the restart still comes.
#[test]
fn with_no_turn_end_the_grace_counts_from_the_request() {
    let asked = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let due = asked + FRESH_CONTEXT_REPLY_GRACE;
    let second = Duration::from_secs(1);
    let idle = agent(AgentState::Idle, None);

    assert!(!reply_overdue(&idle,
                           ReplyClock { requested_at: Some(asked),
                                        ..untouched(due - second) }));
    assert!(reply_overdue(&idle,
                          ReplyClock { requested_at: Some(asked),
                                       ..untouched(due) }));
    assert!(!reply_overdue(&idle,
                           ReplyClock { requested_at: Some(asked),
                                        last_user_activity: Some(asked + second),
                                        ..untouched(due) }));

    let finished = agent(AgentState::Idle, Some(asked - FRESH_CONTEXT_REPLY_GRACE));
    assert!(reply_overdue(&finished,
                          ReplyClock { requested_at: Some(asked),
                                       ..untouched(asked) }),
            "a recorded turn end is what counts");
}
