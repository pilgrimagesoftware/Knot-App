//! One agent row's context menu: which entries appear, in what order, and
//! where the dividers fall.
//!
//! Asserted against the Swift reference's ordering, since the menu is a
//! port of it - `openspec/specs/agent-list-ui/spec.md`.

use std::path::PathBuf;

use uuid::Uuid;

use crate::agent_editor::created_agent_type;
use crate::agent_editor::persona_choices;
use crate::agent_menu_entries::AgentMenuEntry;
use crate::agent_menu_entries::AgentMenuFacts;
use crate::agent_menu_entries::agent_context_menu_entries;
use crate::tests::workspace;
use crate::workspace_window::agent_menu_facts;

#[test]
fn agent_context_menu_matches_the_swift_reference_order_for_a_full_menu() {
    let facts = AgentMenuFacts { is_companion:           false,
                                 is_shell:               false,
                                 has_move_targets:       true,
                                 has_markdown_history:   true,
                                 has_config_files:       true,
                                 is_running:             true,
                                 is_panel_mode:          true,
                                 can_lock:               true,
                                 can_unlock:             false,
                                 can_hold:               true,
                                 can_release:            false,
                                 can_autopilot_off:      true,
                                 can_autopilot_on:       false,
                                 restores_conversations: true, };
    assert_eq!(agent_context_menu_entries(facts),
               vec![AgentMenuEntry::NewCompanion,
                    AgentMenuEntry::NewShellCompanion,
                    AgentMenuEntry::Separator,
                    AgentMenuEntry::EditAgent,
                    AgentMenuEntry::ForkAgent,
                    AgentMenuEntry::DuplicateAgent,
                    AgentMenuEntry::Separator,
                    AgentMenuEntry::MoveToWorkspace,
                    AgentMenuEntry::SaveToBench,
                    AgentMenuEntry::BenchAgent,
                    AgentMenuEntry::Separator,
                    AgentMenuEntry::OpenIn,
                    AgentMenuEntry::MarkdownFiles,
                    AgentMenuEntry::ConfigFiles,
                    AgentMenuEntry::Separator,
                    AgentMenuEntry::AgentInfo,
                    AgentMenuEntry::RegisterAgent,
                    AgentMenuEntry::LockAgent,
                    AgentMenuEntry::HoldAgent,
                    AgentMenuEntry::AutopilotOff,
                    AgentMenuEntry::Deactivate,
                    AgentMenuEntry::DeactivateWithNewSession,
                    AgentMenuEntry::RestartAgent,
                    AgentMenuEntry::RestartWithNewConversation,
                    AgentMenuEntry::RemoveAgent]);
}

/// Agent Info reports what a Panel-mode agent's ACP session said about
/// itself on `initialize` (#591). A Terminal-mode agent has no such session,
/// so the item is absent for one rather than offered and empty.
#[test]
fn agent_info_is_offered_only_for_a_panel_mode_agent() {
    let terminal = agent_context_menu_entries(AgentMenuFacts::default());
    assert!(!terminal.contains(&AgentMenuEntry::AgentInfo),
            "{terminal:?}");

    let panel = agent_context_menu_entries(AgentMenuFacts { is_panel_mode: true,
                                                            ..Default::default() });
    let info = panel.iter()
                    .position(|entry| *entry == AgentMenuEntry::AgentInfo);
    let register = panel.iter()
                        .position(|entry| *entry == AgentMenuEntry::RegisterAgent);
    assert_eq!(info.zip(register).map(|(i, r)| r == i + 1),
               Some(true),
               "Agent Info heads the session group, directly above Register Agent: {panel:?}");
}

/// The fact is read off the agent's view mode: a coding agent runs in Panel
/// mode over ACP, a shell in Terminal mode with no ACP session at all.
#[test]
fn agent_menu_facts_read_panel_mode_off_the_agents_view_mode() {
    let mut store = knot_agents::AgentStore::new();
    let coding = store.create("~/alpha", knot_agents::CreateOptions::default());
    let shell =
        store.create("~/alpha",
                knot_agents::CreateOptions { agent_type:
                                                 Some(knot_core::agent_type::SHELL.to_string()),
                                             ..Default::default() });

    assert!(agent_menu_facts(&store, coding).0.is_panel_mode);
    assert!(!agent_menu_facts(&store, shell).0.is_panel_mode);
}

/// Restart with New Conversation sits directly after Restart Agent, whose
/// other half it is.
#[test]
fn restart_with_new_conversation_follows_restart_agent() {
    let entries =
        agent_context_menu_entries(AgentMenuFacts::default().with_restored_conversations(true));
    let restart = entries.iter()
                         .position(|entry| *entry == AgentMenuEntry::RestartAgent);
    let new_conversation =
        entries.iter()
               .position(|entry| *entry == AgentMenuEntry::RestartWithNewConversation);
    assert_eq!(restart.zip(new_conversation).map(|(r, n)| n == r + 1),
               Some(true),
               "{entries:?}");
}

/// A shell has no conversation to keep or discard, so it gets Restart Agent
/// alone; a companion is restarted with its owner, so it gets neither.
#[test]
fn restart_with_new_conversation_is_for_owners_that_are_not_shells() {
    let shell = agent_context_menu_entries(AgentMenuFacts { is_shell: true,
                                                            ..Default::default() });
    assert!(shell.contains(&AgentMenuEntry::RestartAgent));
    assert!(!shell.contains(&AgentMenuEntry::RestartWithNewConversation));

    let companion = agent_context_menu_entries(AgentMenuFacts { is_companion: true,
                                                                ..Default::default() });
    assert!(!companion.contains(&AgentMenuEntry::RestartWithNewConversation));
}

#[test]
fn agent_context_menu_omits_companion_actions_for_companions() {
    let facts = AgentMenuFacts { is_companion:           true,
                                 is_shell:               true,
                                 has_move_targets:       true,
                                 has_markdown_history:   false,
                                 has_config_files:       false,
                                 is_running:             false,
                                 is_panel_mode:          false,
                                 can_lock:               true,
                                 can_unlock:             false,
                                 can_hold:               true,
                                 can_release:            false,
                                 can_autopilot_off:      true,
                                 can_autopilot_on:       false,
                                 restores_conversations: true, };
    assert_eq!(agent_context_menu_entries(facts),
               vec![AgentMenuEntry::EditAgent,
                    AgentMenuEntry::Separator,
                    AgentMenuEntry::OpenIn,
                    AgentMenuEntry::Separator,
                    AgentMenuEntry::RemoveAgent]);
}

/// The store-reading half of the menu: which workspaces an agent can move
/// to, and whether it has markdown history. A detached workspace lives in
/// its own window and is not a move target; neither is the agent's own.
#[test]
fn agent_menu_facts_exclude_the_agents_own_workspace_and_detached_ones() {
    let mut store = knot_agents::AgentStore::new();
    let here = workspace("Here");
    let there = workspace("There");
    let detached = workspace("Detached");
    let detached_id = detached.id;
    let (here_id, there_id) = (here.id, there.id);
    store.add_workspace(here);
    store.add_workspace(there);
    store.add_workspace(detached);
    // Detachment is arrangement, so it is set on the UI state rather than on
    // the workspace record.
    store.set_workspace_detached(detached_id, true);
    store.set_current_workspace(here_id);
    let id = store.create("~/alpha", knot_agents::CreateOptions::default());

    let (facts, move_targets, history) = agent_menu_facts(&store, id);

    assert!(facts.has_move_targets);
    assert_eq!(move_targets.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
               vec![there_id],
               "only the other attached workspace is a target");
    assert!(!facts.has_markdown_history);
    assert!(history.is_empty());
    assert!(!facts.is_companion);
    assert!(!facts.is_shell);
}

#[test]
fn agent_menu_facts_report_a_companion_and_its_markdown_history() {
    let mut store = knot_agents::AgentStore::new();
    let ws = workspace("One");
    let ws_id = ws.id;
    store.add_workspace(ws);
    store.set_current_workspace(ws_id);
    let owner = store.create("~/alpha", knot_agents::CreateOptions::default());
    let companion = store.create_shell_companion(owner).unwrap();
    store.set_markdown_panel(companion, PathBuf::from("/tmp/plan.md"), false)
         .unwrap();

    let (facts, move_targets, history) = agent_menu_facts(&store, companion);

    assert!(facts.is_companion);
    assert!(facts.is_shell);
    assert!(!facts.has_move_targets,
            "the only workspace is the agent's own");
    assert!(move_targets.is_empty());
    assert!(facts.has_markdown_history);
    assert_eq!(history, vec![PathBuf::from("/tmp/plan.md")]);
}

/// A menu opened on an agent that is already gone must not invent facts
/// for it - the row can outlive the agent by a frame.
#[test]
fn agent_menu_facts_are_empty_for_a_missing_agent() {
    let store = knot_agents::AgentStore::new();
    let (facts, move_targets, history) = agent_menu_facts(&store, Uuid::new_v4());
    assert_eq!(facts, AgentMenuFacts::default());
    assert!(move_targets.is_empty());
    assert!(history.is_empty());
}

/// "New Companion…" routes through the editor, which has an agent-type
/// picker; a companion created as anything but `shell` is one the MCP
/// `create-agent` tool would refuse and `create_shell_companion` cannot
/// produce, so the editor must not be able to make one either.
#[test]
fn a_companion_is_always_created_as_a_shell_agent() {
    assert_eq!(created_agent_type(true, "claude"), "shell");
    assert_eq!(created_agent_type(true, "shell"), "shell");
    assert_eq!(created_agent_type(false, "claude"), "claude");
}

/// The editor's persona picker offers the *active* list, not the stored
/// one: `openspec/specs/personas/spec.md` - "Active versus stored
/// personas" - reserves the stored list for persistence and requires the
/// active list for selection, so a soft-deleted system persona must not be
/// assignable here. The active list is also the sorted one, which is the
/// order the picker should read in.
#[test]
fn the_persona_picker_offers_active_personas_only_in_sorted_order() {
    let mut settings = knot_core::Settings::default();
    settings.personas = vec![knot_core::Persona { id:           Uuid::new_v4(),
                                                  name:         "beta".to_string(),
                                                  instructions: String::new(),
                                                  persona_type: knot_core::PersonaType::User,
                                                  state:        knot_core::PersonaState::Enabled, },
                             knot_core::Persona { id:           Uuid::new_v4(),
                                                  name:         "Alpha".to_string(),
                                                  instructions: String::new(),
                                                  persona_type: knot_core::PersonaType::User,
                                                  state:        knot_core::PersonaState::Enabled, },
                             knot_core::Persona { id:           Uuid::new_v4(),
                                                  name:         "Gone".to_string(),
                                                  instructions: String::new(),
                                                  persona_type: knot_core::PersonaType::System,
                                                  state:        knot_core::PersonaState::Deleted, },];

    let names: Vec<String> = persona_choices(&settings).into_iter()
                                                       .map(|persona| persona.name)
                                                       .collect();

    assert_eq!(names, vec!["Alpha".to_string(), "beta".to_string()]);
}

/// 3.3: Deactivate is there only while there is a session to stop, and it
/// sits immediately above Restart Agent when it is.
#[test]
fn agent_context_menu_offers_deactivate_only_for_a_running_agent() {
    let stopped = agent_context_menu_entries(AgentMenuFacts::default());
    assert!(!stopped.contains(&AgentMenuEntry::Deactivate),
            "a passive agent that never started has nothing to stop");

    let running = agent_context_menu_entries(AgentMenuFacts { is_running: true,
                                                              ..Default::default() });
    let deactivate = running.iter()
                            .position(|entry| *entry == AgentMenuEntry::Deactivate);
    let restart = running.iter()
                         .position(|entry| *entry == AgentMenuEntry::RestartAgent);
    assert_eq!(deactivate.zip(restart).map(|(d, r)| r == d + 1),
               Some(true),
               "Deactivate sits immediately above Restart Agent: {running:?}");
}

/// A running companion can be stopped on its own, even though it cannot be
/// restarted independently of its owner.
#[test]
fn agent_context_menu_offers_deactivate_for_a_running_companion() {
    let entries = agent_context_menu_entries(AgentMenuFacts { is_companion: true,
                                                              is_shell: true,
                                                              is_running: true,
                                                              ..Default::default() });
    assert!(entries.contains(&AgentMenuEntry::Deactivate));
    assert!(!entries.contains(&AgentMenuEntry::RestartAgent));
}

/// `agent_menu_facts` reads liveness from the store, so the menu reflects
/// what is running at the moment it opens.
#[test]
fn agent_menu_facts_report_whether_the_agent_is_running() {
    let mut store = knot_agents::AgentStore::new();
    let ws = workspace("One");
    let ws_id = ws.id;
    store.add_workspace(ws);
    store.set_current_workspace(ws_id);
    let id = store.create("~/alpha", knot_agents::CreateOptions::default());

    assert!(!agent_menu_facts(&store, id).0.is_running);

    store.set_activated(id, true);
    assert!(agent_menu_facts(&store, id).0.is_running);
}

#[test]
fn agent_context_menu_hides_register_for_a_shell_agent() {
    let facts = AgentMenuFacts { is_shell: true,
                                 ..Default::default() };
    assert!(!agent_context_menu_entries(facts).contains(&AgentMenuEntry::RegisterAgent));
    assert!(agent_context_menu_entries(AgentMenuFacts { is_shell: false,
                                                        ..Default::default() })
        .contains(&AgentMenuEntry::RegisterAgent));
}

#[test]
fn agent_context_menu_hides_move_to_workspace_without_a_target() {
    assert!(!agent_context_menu_entries(AgentMenuFacts::default())
        .contains(&AgentMenuEntry::MoveToWorkspace));
    assert!(agent_context_menu_entries(AgentMenuFacts { has_move_targets: true,
                                                        ..Default::default() })
        .contains(&AgentMenuEntry::MoveToWorkspace));
}

#[test]
fn agent_context_menu_hides_markdown_files_without_history() {
    assert!(!agent_context_menu_entries(AgentMenuFacts::default())
        .contains(&AgentMenuEntry::MarkdownFiles));
    assert!(agent_context_menu_entries(AgentMenuFacts { has_markdown_history: true,
                                                        ..Default::default() })
        .contains(&AgentMenuEntry::MarkdownFiles));
}

/// Every hidden group must take its divider with it - the menu can never
/// open on a separator, end on one, or show two in a row.
#[test]
fn agent_context_menu_never_emits_a_stray_divider() {
    for is_companion in [false, true] {
        for is_shell in [false, true] {
            for has_move_targets in [false, true] {
                for has_markdown_history in [false, true] {
                    for (is_running, is_panel_mode) in
                        [(false, false), (false, true), (true, false), (true, true)]
                    {
                        let locked = is_running;
                        let facts = AgentMenuFacts { is_companion,
                                                     is_shell,
                                                     has_move_targets,
                                                     has_markdown_history,
                                                     has_config_files: has_markdown_history,
                                                     is_running,
                                                     is_panel_mode,
                                                     can_lock: !locked,
                                                     can_unlock: locked,
                                                     can_hold: !locked,
                                                     can_release: locked,
                                                     can_autopilot_off: !locked,
                                                     can_autopilot_on: locked,
                                                     restores_conversations: true };
                        let entries = agent_context_menu_entries(facts);
                        assert_ne!(entries.first(),
                                   Some(&AgentMenuEntry::Separator),
                                   "{facts:?}");
                        assert_ne!(entries.last(),
                                   Some(&AgentMenuEntry::Separator),
                                   "{facts:?}");
                        assert!(!entries.windows(2).any(|pair| pair
                                                               == [AgentMenuEntry::Separator,
                                                                   AgentMenuEntry::Separator]),
                                "{facts:?}");
                    }
                }
            }
        }
    }
}

/// #310: the row offers whichever of Lock and Unlock applies, never both,
/// and neither for a shell agent, which messaging has no place for.
#[test]
fn the_context_menu_offers_lock_or_unlock_by_the_agents_state() {
    let unlocked = agent_context_menu_entries(AgentMenuFacts { can_lock: true,
                                                               ..Default::default() });
    assert!(unlocked.contains(&AgentMenuEntry::LockAgent));
    assert!(!unlocked.contains(&AgentMenuEntry::UnlockAgent));

    let locked = agent_context_menu_entries(AgentMenuFacts { can_unlock: true,
                                                             ..Default::default() });
    assert!(locked.contains(&AgentMenuEntry::UnlockAgent));
    assert!(!locked.contains(&AgentMenuEntry::LockAgent));

    let shell = agent_context_menu_entries(AgentMenuFacts { is_shell: true,
                                                            can_lock: true,
                                                            ..Default::default() });
    assert!(!shell.contains(&AgentMenuEntry::LockAgent));
}

/// The facts are read from the store when the menu opens, so the item
/// follows the agent's lock.
#[test]
fn the_menu_facts_follow_the_agents_lock() {
    let mut store = knot_agents::AgentStore::new();
    let id = store.create("/tmp/a", knot_agents::CreateOptions::default());

    let (facts, ..) = agent_menu_facts(&store, id);
    assert!(facts.can_lock && !facts.can_unlock);

    store.set_locked(id, true);
    let (facts, ..) = agent_menu_facts(&store, id);
    assert!(facts.can_unlock && !facts.can_lock);
}

/// #323: the row offers whichever of Turn Off and Turn On Autopilot applies,
/// never both, neither for a shell agent, and neither while Autopilot is
/// off in Settings.
#[test]
fn the_context_menu_offers_turning_autopilot_off_or_on_by_the_agent() {
    let following =
        agent_context_menu_entries(AgentMenuFacts { can_autopilot_off: true,
                                                    ..Default::default() }.with_autopilot(true));
    assert!(following.contains(&AgentMenuEntry::AutopilotOff));
    assert!(!following.contains(&AgentMenuEntry::AutopilotOn));

    let off =
        agent_context_menu_entries(AgentMenuFacts { can_autopilot_on: true,
                                                    ..Default::default() }.with_autopilot(true));
    assert!(off.contains(&AgentMenuEntry::AutopilotOn));
    assert!(!off.contains(&AgentMenuEntry::AutopilotOff));

    let disabled =
        agent_context_menu_entries(AgentMenuFacts { can_autopilot_off: true,
                                                    can_autopilot_on: true,
                                                    ..Default::default() }.with_autopilot(false));
    assert!(!disabled.contains(&AgentMenuEntry::AutopilotOff));
    assert!(!disabled.contains(&AgentMenuEntry::AutopilotOn));

    let shell =
        agent_context_menu_entries(AgentMenuFacts { is_shell: true,
                                                    can_autopilot_off: true,
                                                    ..Default::default() }.with_autopilot(true));
    assert!(!shell.contains(&AgentMenuEntry::AutopilotOff));
}

/// The facts follow the agent's own setting in the store.
#[test]
fn the_menu_facts_follow_the_agents_autopilot_setting() {
    let mut store = knot_agents::AgentStore::new();
    let id = store.create("/tmp/a", knot_agents::CreateOptions::default());

    let (facts, ..) = agent_menu_facts(&store, id);
    assert!(facts.can_autopilot_off && !facts.can_autopilot_on);

    store.set_autopilot_off(id, true);
    let (facts, ..) = agent_menu_facts(&store, id);
    assert!(facts.can_autopilot_on && !facts.can_autopilot_off);
}

/// #27: Config Files follows the agent's type - a coding agent has one, a
/// shell does not.
#[test]
fn config_files_follows_the_agent_type() {
    let mut store = knot_agents::AgentStore::new();
    let space = workspace("W");
    let workspace_id = space.id;
    store.add_workspace(space);
    let coding = store.create("/tmp/a",
                              knot_agents::CreateOptions { workspace_id: Some(workspace_id),
                                                           ..Default::default() });
    let shell = store.create("/tmp/b",
                             knot_agents::CreateOptions { workspace_id: Some(workspace_id),
                                                          agent_type: Some("shell".into()),
                                                          ..Default::default() });

    assert!(agent_menu_facts(&store, coding).0.has_config_files);
    assert!(!agent_menu_facts(&store, shell).0.has_config_files);
    assert!(!agent_context_menu_entries(agent_menu_facts(&store, shell).0)
                .contains(&AgentMenuEntry::ConfigFiles));
}
