//! Hold Agent and Release Agent in the agent's context menu and the Agents
//! menu (#708). The two share their entries and what an entry does, so the
//! window tests dispatch the Agents menu's actions.

use gpui_kit::{Action, TestAppContext};

use super::{Fixture, fixture};
use crate::agent_menu::{AgentMenuHoldAgent, AgentMenuReleaseAgent};
use crate::agent_menu_entries::{AgentMenuEntry, agent_context_menu_entries};
use crate::in_window_menu::is_item_available;
use crate::workspace_window::agent_menu_facts;
use crate::workspace_window::prompt_queue::PromptOrigin;

impl Fixture {
    fn choose(&mut self, action: impl Action) {
        self.window.dispatch_action(action);
        self.window.run_until_parked();
    }

    /// Whether Hold Agent and Release Agent are enabled, in the system's menu
    /// bar and in the window's own menu.
    fn enabled(&mut self) -> (bool, bool) {
        let root = self.view
                       .read_with(&self.window, |view, _| view.root_focus.clone());
        self.window.update(|window, cx| {
                       let [hold, release] = [&AgentMenuHoldAgent as &dyn Action,
                                              &AgentMenuReleaseAgent].map(|action| {
                                                 let system =
                                                     window.is_action_available(action, cx);
                                                 let in_window = is_item_available(action,
                                                                                   Some(&root),
                                                                                   window,
                                                                                   cx);
                                                 assert_eq!(system, in_window, "{}", action.name());
                                                 system
                                             });
                       (hold, release)
                   })
    }
}

/// "Hold from a menu during a turn".
#[gpui_kit::test]
fn the_menu_holds_and_releases_during_a_turn(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.send("work", PromptOrigin::User);
    fixture.send("check your inbox", PromptOrigin::InboxNudge);
    assert_eq!(fixture.queued(), [PromptOrigin::InboxNudge]);
    assert_eq!(fixture.enabled(), (true, false));

    fixture.choose(AgentMenuHoldAgent);

    assert!(fixture.held());
    assert!(fixture.shown("panel-hold-strip"));
    assert_eq!(fixture.queued(), [], "withdrawn, as the button does");
    assert_eq!(fixture.enabled(), (false, true));

    fixture.choose(AgentMenuReleaseAgent);

    assert!(!fixture.held());
    assert!(!fixture.shown("panel-hold-strip"));
    assert_eq!(fixture.enabled(), (true, false));
}

/// Releasing takes the strip away with its focused button; the menus have to
/// go on working.
#[gpui_kit::test]
fn the_menus_work_after_releasing_with_the_strip_focused(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.hold();
    // The strip's Release is the nearest tab stop before the composer.
    fixture.focus_before_composer(1);

    fixture.choose(AgentMenuReleaseAgent);

    assert!(!fixture.held());
    assert_eq!(fixture.enabled(), (true, false));
}

/// "No agent to hold".
#[gpui_kit::test]
fn both_items_are_disabled_with_no_agent_selected(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.update(|view, _| view.selected_agent = None);
    assert_eq!(fixture.enabled(), (false, false));
}

/// The items an agent is offered: one of the two, and none for an agent with
/// no conversation to read. A held one can always be released.
#[test]
fn the_items_follow_the_agent() {
    let mut store = knot_agents::AgentStore::new();
    let id = store.create("/tmp/a", knot_agents::CreateOptions::default());
    let shell =
        store.create("/tmp/b",
                     knot_agents::CreateOptions { agent_type:
                                                      Some(knot_core::agent_type::SHELL.into()),
                                                  ..Default::default() });
    let offered = |store: &knot_agents::AgentStore, id| {
        agent_context_menu_entries(agent_menu_facts(store, id).0)
            .into_iter()
            .filter(|entry| matches!(entry, AgentMenuEntry::HoldAgent | AgentMenuEntry::ReleaseAgent))
            .collect::<Vec<_>>()
    };
    store.set_activated(shell, true);
    assert_eq!(offered(&store, shell), [], "a shell");
    assert_eq!(offered(&store, id), [], "not running");

    store.set_activated(id, true);
    assert_eq!(offered(&store, id), [AgentMenuEntry::HoldAgent]);

    store.set_held(id, true);
    assert_eq!(offered(&store, id), [AgentMenuEntry::ReleaseAgent]);
}
