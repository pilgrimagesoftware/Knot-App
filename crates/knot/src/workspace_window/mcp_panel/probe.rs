//! Starting probes and landing their results on a frame.
//!
//! Contract: `openspec/specs/agent-mcp-status/spec.md` - "Probing is bounded
//! and runs off the render path".
//!
//! Two rules shape everything here, and both are `.claude/rules/rust-
//! structure.md`'s:
//!
//! - **No I/O on the render path.** A probe runs an agent's CLI, which
//!   health-checks every configured server over the network. On the render path
//!   that would run per keystroke.
//! - **Off-thread results must reach a frame.** [`Self::mcp_probe_tick`] is the
//!   single place the results queue is drained, and it is called from
//!   `repaint_poll_tick`'s chain. Nothing else may drain it.
//!
//! Probing is *event-driven, not ticked*. It starts when the section first
//! becomes visible for a running Panel agent, when the user refreshes, and
//! when a delegated terminal exits - never on an interval. An MCP health
//! check crosses the network; putting it on the three-second cadence the
//! process sampler uses would be a different change with a different cost.

use knot_core::ViewMode;
use knot_mcp_probe::{CommandRunner, Inventory, ProbePlan, ScopedRemoval, ServerRow};
use uuid::Uuid;

use super::state::{McpSection, ProbeClaim};
use crate::workspace_window::WorkspaceWindow;

/// Whether a shown agent may be probed, given its view mode and whether it
/// has a live session.
///
/// A free function for the same reason `processes::session_root` is one: it
/// is the whole gate, and a gate that can only be exercised by standing up a
/// window is a gate nothing checks. Takeover and selection are decided by the
/// caller, which owns them.
pub(crate) fn probes(view_mode: Option<ViewMode>, session_root: Option<u32>) -> bool {
    // Terminal mode is excluded by design, not by accident: those agents
    // have a real PTY, so the agent's own `/mcp` already works there.
    view_mode == Some(ViewMode::Panel) && session_root.is_some()
}

impl WorkspaceWindow {
    /// One tick of the MCP probe, from the repaint poll.
    ///
    /// Answers whether anything landed, so the poll repaints for a result
    /// and not for the ticks that find nothing.
    pub(in crate::workspace_window) fn mcp_probe_tick(&mut self, cx: &gpui_kit::App) -> bool {
        // Both drains run every tick: locals, not an `||`, so one landing
        // cannot skip the other.
        let landed = self.drain_mcp_probes(cx);
        let tools_landed = self.drain_mcp_tools();
        self.request_first_mcp_probe();
        self.claim_mcp_probe(cx);

        landed || tools_landed
    }

    /// This agent's section, or `None` if it has never been shown.
    pub(in crate::workspace_window) fn mcp_section(&self, agent_id: Uuid) -> Option<&McpSection> {
        self.mcp_sections.get(&agent_id)
    }

    /// Whether a probe for this agent is running now.
    ///
    /// Read from the in-flight set rather than stored on the section: a
    /// claim frees on drop, so an unwind cannot leave the header saying
    /// "checking" forever.
    pub(in crate::workspace_window) fn mcp_probing(&self, agent_id: Uuid) -> bool {
        self.mcp_in_flight.lock().contains(&agent_id)
    }

    /// Opens or shuts the section, answering its new state.
    ///
    /// Opening it shuts the processes section beside it. The two share a row
    /// while collapsed and an open one takes the full width, so both open at
    /// once has nowhere to go. Done here rather than at the click handler so
    /// every caller gets it.
    pub(in crate::workspace_window) fn toggle_mcp_section(&mut self, agent_id: Uuid) -> bool {
        let opened = self.mcp_sections.entry(agent_id).or_default().toggle();

        if opened {
            self.collapse_process_section(agent_id);
        }

        opened
    }

    /// Shuts this agent's MCP section, if it has one.
    pub(in crate::workspace_window) fn collapse_mcp_section(&mut self, agent_id: Uuid) {
        if let Some(section) = self.mcp_sections.get_mut(&agent_id) {
            section.collapse();
        }
    }

    /// Asks for a probe of this agent: the refresh action, and the
    /// delegated terminal's exit.
    pub(in crate::workspace_window) fn request_mcp_probe(&mut self, agent_id: Uuid) {
        self.mcp_sections.entry(agent_id).or_default().request();
    }

    /// Drops everything this agent's section held. Called from session
    /// teardown, where every other per-agent map is pruned.
    pub(in crate::workspace_window) fn forget_mcp_section(&mut self, agent_id: Uuid) {
        self.mcp_sections.remove(&agent_id);
    }

    /// The agent a probe may run for: shown, running, and in Panel mode.
    ///
    /// "Running" is [`Self::agent_session_root`] having an answer, which is
    /// `agent-processes`' own definition - never started, deactivated,
    /// mid-restart and exited all report nothing. Reusing it rather than
    /// reading `AgentState` keeps one meaning of the word: `AgentState`
    /// distinguishes idle from working, which is not the question here.
    ///
    /// Terminal-mode agents are excluded by design rather than by accident -
    /// their own `/mcp` works, because they have a real PTY to type it into.
    fn mcp_probe_target(&self) -> Option<Uuid> {
        if self.view_mode.is_takeover() {
            return None;
        }

        let agent_id = self.selected_agent?;

        // Scoped: `agent_session_root` takes the same lock, and
        // `parking_lot::Mutex` is not reentrant.
        let view_mode = {
            let store = self.store.lock();
            store.agent(agent_id).map(|agent| agent.view_mode)
        };

        probes(view_mode, self.agent_session_root(agent_id)).then_some(agent_id)
    }

    /// Asks for the first probe when a section becomes visible.
    fn request_first_mcp_probe(&mut self) {
        let Some(agent_id) = self.mcp_probe_target()
        else {
            return;
        };

        let section = self.mcp_sections.entry(agent_id).or_default();
        if section.needs_first_probe() {
            section.request();
        }
    }

    /// Starts a probe if one was asked for and none is already running.
    fn claim_mcp_probe(&mut self, cx: &gpui_kit::App) {
        let Some(agent_id) = self.mcp_probe_target()
        else {
            return;
        };

        // Peeked, not taken. Taking it here and then returning early below
        // would lose the request permanently: the section has asked once, so
        // nothing asks again, and it sits on "not checked yet" while nothing
        // will ever check. That is `claim_refresh`'s "claim that never
        // records" in a different shape, and it does not fail a test -
        // the symptom is an absence.
        if !self.mcp_sections
                .get(&agent_id)
                .is_some_and(McpSection::wants_probe)
        {
            return;
        }

        let Some(plan) = self.mcp_probe_plan(agent_id, cx)
        else {
            return;
        };

        // Claimed before the spawn, the way `claim_process_sample` does:
        // work this slow must not be asked for twice while the first is
        // still running.
        let Some(claim) = ProbeClaim::claim(&self.mcp_in_flight, &self.mcp_results, agent_id)
        else {
            // In flight. The request is dropped rather than queued, per the
            // spec - the running probe's result answers this one too - and
            // dropping it here is deliberate, not an early return. A removal
            // is the exception: the running probe does not perform it, so
            // its request waits for the next tick (#549).
            if let Some(section) = self.mcp_sections.get_mut(&agent_id) {
                section.yield_to_running_probe();
            }
            return;
        };

        // Nothing between here and the spawn may fail.
        self.take_mcp_request(agent_id);
        let removal = self.mcp_sections
                          .get_mut(&agent_id)
                          .map_or_else(Vec::new, McpSection::take_removal);

        // `spawn_blocking`, not `spawn`: the probe runs a subprocess and
        // blocks until it has drained its output.
        self.runtime.spawn_blocking(move || {
                        let runner = CommandRunner::new();
                        claim.report_removal(knot_mcp_probe::remove_then_probe(&runner, &removal,
                                                                               &plan));
                    });
    }

    /// The commands that would remove `copy` - an entry of the agent's own
    /// configuration - from every scope defining it, run as the probe runs
    /// (#549). Empty when this agent's CLI offers no such removal, or no
    /// scope is known to define the entry.
    ///
    /// No I/O: the plan is built from the store and settings, and the scopes
    /// were recorded by the probe that produced `copy`.
    pub(in crate::workspace_window) fn mcp_removal(&self, agent_id: Uuid, copy: &ServerRow,
                                                   cx: &gpui_kit::App)
                                                   -> Vec<ScopedRemoval> {
        self.mcp_probe_plan(agent_id, cx)
            .map_or_else(Vec::new, |plan| knot_mcp_probe::removal_for(&plan, copy))
    }

    /// Asks for `copy` to be removed from the agent's configuration, then a
    /// probe to show the result. Answers whether there was anything to run.
    pub(in crate::workspace_window) fn request_mcp_removal(&mut self, agent_id: Uuid,
                                                           copy: &ServerRow, cx: &gpui_kit::App)
                                                           -> bool {
        let removal = self.mcp_removal(agent_id, copy, cx);
        if removal.is_empty() {
            return false;
        }
        self.mcp_sections
            .entry(agent_id)
            .or_default()
            .request_removal(removal);
        true
    }

    /// Consumes this agent's pending probe request.
    fn take_mcp_request(&mut self, agent_id: Uuid) {
        if let Some(section) = self.mcp_sections.get_mut(&agent_id) {
            section.take_request();
        }
    }

    /// What to run for this agent, in its own directory and environment.
    fn mcp_probe_plan(&self, agent_id: Uuid, cx: &gpui_kit::App) -> Option<ProbePlan> {
        let (agent_type, folder) = {
            let store = self.store.lock();
            let agent = store.agent(agent_id)?;
            (agent.agent_type.clone(), agent.folder.clone())
        };

        // The same resolver the handover uses, so the probe reads the
        // configuration of the installation the flow would open. Two
        // resolvers would drift invisibly.
        let program = self.mcp_program_for(&agent_type, cx);

        // The same `PATH` the ACP adapter is launched with. Knot started
        // from Finder inherits launchd's, which names no directory any agent
        // CLI is installed in, so a probe run under it would report every
        // CLI missing on a machine that has them all.
        let env = vec![("PATH".to_owned(), knot_core::exec_path::search_path())];

        Some(knot_mcp_probe::plan_for(&agent_type, &folder, env, program.as_deref()))
    }

    /// Moves finished probes into their sections, answering whether any
    /// arrived since the last tick.
    ///
    /// The only drain of `mcp_results`. A second reader would consume a
    /// result this one then reports as absent - the "flag read and then
    /// discarded" shape that has broken this chain before.
    ///
    /// Each inventory that lands also clears the dismissal of any server it
    /// reports connected (#417), in one save for the tick.
    fn drain_mcp_probes(&mut self, cx: &gpui_kit::App) -> bool {
        let finished = std::mem::take(&mut *self.mcp_results.lock());
        if finished.is_empty() {
            return false;
        }

        let landed: Vec<Inventory> =
            finished.iter()
                    .filter_map(|report| report.outcome.as_ref().ok().cloned())
                    .collect();
        for report in finished {
            let section = self.mcp_sections.entry(report.agent).or_default();
            section.publish(report.outcome);
            if !report.removals_failed.is_empty() {
                section.set_removals_failed(report.removals_failed);
            }
        }
        self.clear_connected_dismissals(&landed, cx);

        true
    }
}

#[cfg(test)]
mod tests;
