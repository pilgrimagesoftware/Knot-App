//! Starting an agent on a fresh conversation for a dispatched task (#331).
//!
//! `dispatch-task` runs on the MCP server's thread and cannot restart a
//! session, so it flags the agent instead
//! (`AgentStore::request_fresh_context`) and this window, which owns the
//! session, carries it out. Not at once: an agent still working on its
//! previous step would lose that work, so the restart waits until it is not
//! Working or awaiting input. The task meanwhile waits in its inbox, and the
//! inbox nudge holds off until the restart has happened, so the agent reads
//! it in the new conversation rather than the old one. `check-messages`
//! holds the task back until then too, for an agent that looks without being
//! nudged (#627), so every path here must end in a restart: a task held for
//! one that never comes is never delivered.
//!
//! A brief the agent read and has not answered also holds the restart
//! (#405), but only for [`FRESH_CONTEXT_REPLY_GRACE`] once the agent is
//! idle and the user has not touched its pane: an idle agent is prompted by
//! nothing, so it never answers, and the held nudge and the held restart would
//! wait on each other for good (#618). The restart reopens the brief, so the
//! new conversation has it. An agent in error is not held at all: it
//! cannot answer, and the restart is what recovers it (#625).
//!
//! An agent the user is holding is not restarted until they release it
//! (#589).

use std::time::SystemTime;

use gpui_kit::Context;
use knot_agents::{Agent, AgentState, AgentStore};
use knot_messaging::MessageStore;
use uuid::Uuid;

use super::idle::{AgentIdle, idle_start};
use super::{WorkspaceWindow, prompt_queue, workspace_agent_ids};
use crate::consts::FRESH_CONTEXT_REPLY_GRACE;
use crate::panel_session::PanelSessionSlot;

impl WorkspaceWindow {
    /// Restarts, without their conversations, this workspace's agents that
    /// asked for a fresh one and are free to go, returning whether any were.
    pub(super) fn restart_for_fresh_context(&mut self, cx: &mut Context<Self>) -> bool {
        self.restart_for_fresh_context_at(SystemTime::now(), cx)
    }

    /// [`Self::restart_for_fresh_context`] as of `now`, for tests.
    pub(super) fn restart_for_fresh_context_at(&mut self, now: SystemTime,
                                               cx: &mut Context<Self>)
                                               -> bool {
        let mut ids = {
            // The free function, under this one lock: the method takes the
            // store lock itself, and `parking_lot` locks are not reentrant.
            let store = self.store.lock();
            let messages = self.messages.lock();
            let is_due = |id: &Uuid| {
                store.agent(*id).is_some_and(|agent| {
                                    self.is_due_a_fresh_context(agent, &store, &messages, now)
                                })
            };
            workspace_agent_ids(&store, self.workspace_id).into_iter()
                                                          .filter(is_due)
                                                          .collect::<Vec<Uuid>>()
        };
        // After the locks: this takes the session's.
        ids.retain(|id| !self.user_prompt_under_way(*id));
        if ids.is_empty() {
            return false;
        }
        self.restart_agents(&ids, false, cx);
        true
    }

    /// Whether `agent` is waiting for a fresh conversation as of `now`, with
    /// neither a turn under way nor an owed reply holding it. Takes both
    /// stores from the caller, which has them locked.
    fn is_due_a_fresh_context(&self, agent: &Agent, store: &AgentStore, messages: &MessageStore,
                              now: SystemTime)
                              -> bool {
        let clock = ReplyClock { requested_at: agent.fresh_context_requested
                                                    .and_then(|task| messages.sent_at(task)),
                                 last_user_activity:
                                     self.agent_idle
                                         .get(&agent.id)
                                         .and_then(AgentIdle::last_user_activity),
                                 now };
        ready_for_fresh_context(agent)
        && !held_for_reply(agent, clock, || {
            messages.has_unanswered(agent.id, |sender| store.agent(sender).is_some())
        })
    }

    /// Whether `id` has a turn running, or a prompt of the user's waiting
    /// for one, that the store does not show yet: it learns of a turn a
    /// channel later, so an agent the user has just answered still reads
    /// Idle, and the restart would discard their answer (#589).
    ///
    /// Only what a session will still get to counts: not a failed prompt or
    /// one behind it, not one its usage limit holds, and nothing in a session
    /// that ended or never connected. Waiting on those would hold the task
    /// for good (#625), and the restart keeps the queue, so none is lost.
    fn user_prompt_under_way(&self, id: Uuid) -> bool {
        let limited = match self.panel_sessions.get(&id).map(|slot| slot.lock()) {
            Some(slot) => match &*slot {
                PanelSessionSlot::Connecting(_) => false,
                PanelSessionSlot::Ready(handle) => {
                    let state = handle.state();
                    let state = state.lock();
                    if state.ended.is_some() {
                        return false;
                    }
                    if state.turn_active {
                        return true;
                    }
                    state.held_by_session_limit(SystemTime::now())
                }
                PanelSessionSlot::Failed(_) | PanelSessionSlot::Retired => return false,
            },
            None => return false,
        };
        self.panel_prompt_queues
            .get(&id)
            .is_some_and(|queue| prompt_queue::sends_a_user_prompt(queue, limited))
    }
}

/// The times that decide how long an owed reply holds a fresh-context
/// restart (see [`reply_overdue`]).
#[derive(Clone, Copy)]
struct ReplyClock {
    /// When the task waiting for the fresh conversation was sent.
    requested_at:       Option<SystemTime>,
    /// When the user last touched the agent's pane.
    last_user_activity: Option<SystemTime>,
    now:                SystemTime,
}

/// Whether `agent` asked for a fresh conversation and has no turn under way
/// that a restart would cut short, and is not held: the user is reading the
/// conversation the restart would replace (#589).
pub(super) fn ready_for_fresh_context(agent: &Agent) -> bool {
    agent.awaits_fresh_context()
    && !agent.held
    && !matches!(agent.state, AgentState::Running | AgentState::Input)
}

/// Whether a reply `agent` owes holds its fresh-context restart: a brief it
/// read and has not answered is work in hand (#405), so the restart waits
/// for the reply, but not forever (#618, see [`reply_overdue`]).
/// `owes_reply` is asked only when the answer depends on it.
///
/// An agent in [`AgentState::Error`] is never held: it cannot reply, and the
/// restart is what recovers it (#625). Running and Input agents are held
/// here as before, though [`ready_for_fresh_context`] already keeps them
/// waiting.
fn held_for_reply(agent: &Agent, clock: ReplyClock, owes_reply: impl FnOnce() -> bool) -> bool {
    match agent.state {
        AgentState::Error => false,
        AgentState::Idle | AgentState::Running | AgentState::Input => {
            !reply_overdue(agent, clock) && owes_reply()
        }
    }
}

/// Whether `agent` has been idle and untouched for
/// [`FRESH_CONTEXT_REPLY_GRACE`] as of `clock.now`, so a reply it still owes
/// no longer holds its fresh-context restart (#618). The grace counts from the
/// later of its last turn ending and the user's last activity in its pane: a
/// user reading or answering its output is the reply #405 waits for. An agent
/// restarted with its conversation kept has had no turn end since, so it
/// counts from `clock.requested_at`, when the waiting task was sent; with
/// nothing to count from it would be held for good (#627). Only
/// [`AgentState::Idle`]: an agent mid-turn may still answer.
fn reply_overdue(agent: &Agent, clock: ReplyClock) -> bool {
    agent.state == AgentState::Idle
    && agent.idle_since
            .or(clock.requested_at)
            .map(|since| idle_start(since, &[clock.last_user_activity]))
            .and_then(|start| clock.now.duration_since(start).ok())
            .is_some_and(|idle| idle >= FRESH_CONTEXT_REPLY_GRACE)
}

#[cfg(test)]
mod tests;
