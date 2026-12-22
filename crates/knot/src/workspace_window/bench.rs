//! The bench from a workspace window: saving an agent to it, benching one
//! (save, then close), and deploying an entry back into this workspace.
//!
//! Contract: `openspec/specs/agent-lifecycle/spec.md` ("Benching an agent",
//! "Bench deployment") and `openspec/specs/agent-list-ui/spec.md`.
//!
//! Every write goes through `settings_global::write_persisting`, onto the
//! live settings surface: the bench is also edited from the Settings window
//! and the bench popover, and a snapshot of it would drop their changes.

use std::path::Path;

use gpui_kit::App;
use gpui_kit::Context;
use gpui_kit::Window;
use knot_agents::Agent;
use knot_core::BenchAgent;
use uuid::Uuid;

use crate::workspace_window::WorkspaceWindow;

/// The bench entry Save to Bench and Bench Agent both write for `agent`:
/// one function, so the two items cannot record different fields.
///
/// Registry metadata and the startup prompt travel with the template, so a
/// saved entry records a role and not just a folder. See
/// `openspec/specs/agent-registry/spec.md`.
pub(crate) fn bench_entry_for(agent: &Agent) -> BenchAgent {
    let mut entry = BenchAgent::new(Uuid::new_v4(),
                                    agent.name.clone(),
                                    Some(agent.avatar.clone()),
                                    agent.folder.clone());
    entry.agent_type = agent.agent_type.clone();
    entry.shell_command = agent.shell_command.clone();
    entry.persona_id = agent.persona_id;
    entry.description = agent.description.clone();
    entry.capabilities = agent.capabilities.clone();
    entry.cost_tier = agent.cost_tier;
    entry.startup_prompt = agent.startup_prompt.clone();
    entry
}

impl WorkspaceWindow {
    /// Save agent `id` to the bench, replacing its own earlier entry - the
    /// same name and folder - but no other agent's (#500).
    pub(in crate::workspace_window) fn save_to_bench(&self, id: Uuid, cx: &App)
                                                     -> knot_core::Result<()> {
        let Some(entry) = self.store.lock().agent(id).map(bench_entry_for)
        else {
            return Ok(());
        };
        crate::settings_global::write_persisting(cx, |settings| settings.add_bench_agent(entry))
    }

    /// Bench agent `id`: save it to the bench, then close it and its
    /// companions. The entry is written first, and if that fails the agent
    /// is left running - closing it after a failed write would lose its
    /// configuration entirely.
    pub(in crate::workspace_window) fn bench_agent(&mut self, id: Uuid, cx: &App)
                                                   -> knot_core::Result<()> {
        self.save_to_bench(id, cx)?;
        self.remove_agent(id, cx);
        Ok(())
    }

    /// Deploy `entry` into this window's workspace and select the new agent.
    ///
    /// When the entry's folder no longer exists, nothing is created and the
    /// entry stays on the bench: a toast that stays until dismissed names it
    /// and offers to remove it or choose another folder (#611). The folder
    /// may only be unmounted or moved, so pruning it unasked would lose a
    /// template the user can still recover.
    pub(in crate::workspace_window) fn deploy_bench_entry(&mut self, entry: &BenchAgent,
                                                          window: &mut Window,
                                                          cx: &mut Context<Self>) {
        let created = self.store
                          .lock()
                          .deploy_bench(entry, Some(self.workspace_id), |folder| {
                              is_directory(folder)
                          });
        match created {
            Some(id) => {
                self.persist_agents(cx);
                self.select_agent(id, false, cx);
            }
            None => missing_folder::report_missing_bench_folder(entry, window, cx),
        }
    }
}

/// Blocking, but a single `stat` on a click, not on the render path.
fn is_directory(folder: &Path) -> bool {
    folder.is_dir()
}

mod missing_folder;

#[cfg(test)]
mod tests;
