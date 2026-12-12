//! A card's status line and the `Status` sort, for agents that have stopped.

use knot_agents::AgentState;
use uuid::Uuid;

use super::*;

fn agent(state: AgentState, has_session: bool) -> DashboardAgent {
    DashboardAgent { id: Uuid::new_v4(),
                     avatar: String::new(),
                     name: String::new(),
                     folder_name: String::new(),
                     state,
                     is_shell: false,
                     header_title: String::new(),
                     input_reason: None,
                     session_limit: None,
                     git_stats: None,
                     has_session,
                     quick_prompt: None }
}

/// #559: a process that exits while waiting on a permission keeps `Input`
/// and its reason. The card says "Not running", so the reason that would
/// contradict it is not shown; a running agent still shows it.
#[test]
fn a_stopped_agent_shows_no_wait_reason() {
    let reason = Some("permission requested for Bash".to_owned());
    let stopped = DashboardAgent { input_reason: reason.clone(),
                                   ..agent(AgentState::Input, false) };
    assert_eq!(stopped.shown(), crate::app_state::ShownState::NotRunning);
    assert_eq!(stopped.reason_line(), None);

    let waiting = DashboardAgent { input_reason: reason.clone(),
                                   ..agent(AgentState::Input, true) };
    assert_eq!(waiting.reason_line(), reason);
}

/// #559 keeps #318: an agent stopped by its usage limit still says when the
/// limit lifts.
#[test]
fn a_stopped_agent_keeps_its_limit_line() {
    let limit = knot_agents::SessionLimit { resets: Some("5:20pm".to_owned()), };
    let limited = DashboardAgent { session_limit: Some(limit.clone()),
                                   ..agent(AgentState::Error, false) };
    assert!(limited.reason_line().is_some());
    assert_eq!(limited.reason_line(),
               crate::app_state::session_limit_resets(&limit));
}

/// #559: the `Status` sort ranks a stopped agent after running idle ones,
/// even when it last held `Running`.
#[test]
fn status_sort_puts_stopped_agents_last() {
    let stale = agent(AgentState::Running, false);
    let idle = agent(AgentState::Idle, true);
    let working = agent(AgentState::Running, true);
    let order: Vec<Uuid> =
        DashboardSort::Status.sorted(vec![stale.clone(), idle.clone(), working.clone()])
                             .iter()
                             .map(|a| a.id)
                             .collect();
    assert_eq!(order, vec![working.id, idle.id, stale.id]);
}
