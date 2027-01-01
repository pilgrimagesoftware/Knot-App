//! Holding a tool call until the user has confirmed it, where D9 requires.

use knot_mcp::ToolCallResult;
use uuid::Uuid;

use super::{
    ConfirmationRequest, await_confirmation, create_agent_request, create_worktree_request,
};
use crate::McpToolCatalog;
use crate::args::optional_str;
use crate::consts;

impl McpToolCatalog {
    /// The error to answer `tool` with instead of running it when it needs
    /// the user's confirmation and did not get it; `None` to run it. Always
    /// `None` unless the user turned confirmation on.
    ///
    /// The request is worked out again after the answer, and the call is
    /// refused if it changed: what runs is exactly what the user saw - a
    /// bench template edited while the dialog was open does not slip a
    /// different command through.
    ///
    /// Before asking, a call that would fail anyway is refused, and so is a
    /// second call from an agent that already has one waiting: one dialog per
    /// agent at a time, so an agent cannot bury the user in them (review of
    /// #522).
    ///
    /// `bound` is the agent the connection belongs to, when it says. A call
    /// that needs confirming but names no agent Knot can put in the dialog is
    /// refused: a dialog asking on behalf of nobody is one the user cannot
    /// judge.
    pub(crate) async fn unconfirmed(&self, tool: &str, arguments: &serde_json::Value,
                                    bound: Option<Uuid>)
                                    -> Option<ToolCallResult> {
        let settings = self.settings.lock().clone();
        if !settings.is_some_and(|settings| settings.read().mcp_confirm_creation) {
            return None;
        }
        let requester = self.requester(tool, arguments, bound);
        let Some(requester) = requester
        else {
            return self.confirmation_request(tool, arguments, (Uuid::nil(), String::new()))
                       .map(|_| {
                           ToolCallResult::error(
                "Refused: this call needs the user's confirmation, but it does not say which \
                 agent is asking. Pass your knot agent ID as agentId.",
            )
                       });
        };
        let request = self.confirmation_request(tool, arguments, requester.clone())?;
        if let Some(invalid) = super::validate::invalid(tool, arguments) {
            return Some(invalid);
        }
        let Some(_waiting) = Waiting::claim(&self.awaiting_confirmation, request.requester)
        else {
            return Some(ToolCallResult::error(
                "Refused: another call from this agent is already waiting for the user's \
                 confirmation. Wait for that answer before asking again.",
            ));
        };
        // Copied out first: a guard alive across the await would hold the
        // lock until the user answers.
        let queue = self.confirmations.lock().clone();
        let confirmed = await_confirmation(queue.as_ref(), request.clone()).await;
        if !confirmed {
            return Some(ToolCallResult::error(
                "Refused: the user did not confirm this call, so nothing was created. Ask the user \
                 before retrying.",
            ));
        }
        (self.confirmation_request(tool, arguments, requester)
             .as_ref()
         != Some(&request)).then(|| {
            ToolCallResult::error("Refused: the call changed while it waited for confirmation, \
                                   so nothing was created.")
        })
    }

    /// What `tool` called with `arguments` needs confirmed, if anything.
    fn confirmation_request(&self, tool: &str, arguments: &serde_json::Value,
                            requester: (Uuid, String))
                            -> Option<ConfirmationRequest> {
        match tool {
            consts::CREATE_AGENT => {
                let bench_agents = self.bench_agents();
                let bench =
                    optional_str(arguments, "benchAgentId").and_then(|id| Uuid::parse_str(id).ok())
                                                           .and_then(|id| {
                                                               bench_agents.iter().find(|bench| {
                                                                                      bench.id == id
                                                                                  })
                                                           });
                create_agent_request(arguments, bench, requester)
            }
            consts::CREATE_WORKTREE => create_worktree_request(arguments, requester),
            _ => None,
        }
    }

    /// The calling agent and its name: `bound`, the agent the connection
    /// belongs to, else the one `agentId` names, by name or by id (the
    /// identity check has already held that to the connection). `None` when
    /// neither names an agent - never the nil id.
    fn requester(&self, tool: &str, arguments: &serde_json::Value, bound: Option<Uuid>)
                 -> Option<(Uuid, String)> {
        let store = self.agents.lock();
        let id =
            bound.or_else(|| crate::identity::claimed_agent(&store, tool, arguments))
                 .or_else(|| {
                     optional_str(arguments, "agentId").and_then(|id| Uuid::parse_str(id).ok())
                 })
                 .filter(|id| !id.is_nil())?;
        let name = store.agent(id)
                        .map_or_else(|| id.to_string(), |agent| agent.name.clone());
        Some((id, name))
    }
}

/// An agent's place in line for a confirmation, released when the call
/// stops waiting however it stops - answered, or the tool call itself
/// dropped.
struct Waiting<'a> {
    waiting:   &'a parking_lot::Mutex<std::collections::HashSet<Uuid>>,
    requester: Uuid,
}

impl<'a> Waiting<'a> {
    /// The place for `requester`, or `None` when it already has one.
    fn claim(waiting: &'a parking_lot::Mutex<std::collections::HashSet<Uuid>>, requester: Uuid)
             -> Option<Self> {
        // The insert's guard is released before a `Waiting` exists: one
        // built for a refused claim would be dropped at once, and its `Drop`
        // would take this lock again and free the holder's place.
        let claimed = waiting.lock().insert(requester);
        claimed.then(|| Self { waiting, requester })
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.waiting.lock().remove(&self.requester);
    }
}
