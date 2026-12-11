//! The shortcuts the menu bar shows beside its standard items, per
//! `app-menu`'s spec.
//!
//! A menu item's key equivalent is looked up by its action, so these tests
//! assert the binding rather than the drawn menu: if the keystroke resolves
//! to the item's action, macOS draws it beside the label.
//!
//! The Edit menu's five items are the reason this file drives a real
//! keymap rather than reading a table. They point at gpui's own text
//! actions, which are bound by the toolkit and not by us, so what pins them
//! is that `cmd-c` still resolves to gpui's `Copy` after our bindings are
//! installed - a knot binding on the same key would out-rank it and break
//! copying in every text field.

use gpui_kit::Action;
use gpui_kit::App;
use gpui_kit::Keystroke;
use gpui_kit::TestAppContext;
// Only the macOS assertions name gpui's text actions: elsewhere it binds
// them to different keys, and those assertions are compiled out.
#[cfg(target_os = "macos")]
use gpui_kit::base::input;

use crate::agent_menu::AgentMenuDuplicateAgent;
use crate::agent_menu::AgentMenuForkAgent;
use crate::agent_menu::AgentMenuNewShellCompanion;
use crate::agent_menu::AgentMenuRemoveAgent;
use crate::agent_menu::AgentMenuRestartAgent;
use crate::agent_menu::AgentMenuRestartWithNewConversation;
use crate::agent_menu::agent_menu_key_bindings;
use crate::app_bootstrap::CloseWindow;
use crate::app_bootstrap::HideApp;
use crate::app_bootstrap::HideOthers;
use crate::app_bootstrap::KnotHelp;
use crate::app_bootstrap::MinimizeWindow;
use crate::app_bootstrap::NewAgent;
use crate::app_bootstrap::NewWorkspace;
use crate::app_bootstrap::OpenCommandCenter;
use crate::app_bootstrap::OpenSettings;
use crate::app_bootstrap::OpenWorkspaces;
use crate::app_bootstrap::Quit;
use crate::app_bootstrap::ReportIssue;
use crate::app_bootstrap::install_actions_and_keys;
use crate::keymap::*;

/// An app with the real key bindings installed, over a throwaway settings
/// file so nothing here touches the developer's own configuration.
fn app_with_bindings(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("failed to make a temp settings directory");
    let settings = knot_core::Settings::with_store_root(dir.path());
    // The directory must outlive the test; leaking the handle keeps the
    // path valid and leaves the files for the OS to reap.
    std::mem::forget(dir);

    let store = std::sync::Arc::new(parking_lot::Mutex::new(knot_agents::AgentStore::new()));
    cx.update(|cx| {
          gpui_kit::init(cx);
          install_actions_and_keys(&settings, store, cx);
      });
}

/// The action the highest-precedence binding for `keystroke` invokes.
///
/// `all_bindings_for_input` ignores key contexts and returns matches in
/// precedence order, which is what lets this ask "who owns this key" of the
/// whole app rather than of one focused element.
fn top_action_for(cx: &App, keystroke: &'static str) -> Option<Box<dyn Action>> {
    let keystroke = Keystroke::parse(keystroke).expect("the test named an unparsable keystroke");
    cx.all_bindings_for_input(&[keystroke])
      .first()
      .map(|binding| binding.action().boxed_clone())
}

#[track_caller]
fn assert_bound(cx: &App, keystroke: &'static str, expected: &dyn Action) {
    let actual = top_action_for(cx, keystroke);
    assert!(actual.as_ref()
                  .is_some_and(|action| action.partial_eq(expected)),
            "{keystroke} should invoke {}, not {:?}",
            expected.name(),
            actual.map(|action| action.name().to_string()));
}

/// Every standard menu item macOS gives a key equivalent has one here,
/// whether or not the behavior behind it is wired up yet. An item whose
/// shortcut is missing reads as one the app does not offer at all.
#[gpui_kit::test]
fn standard_menu_items_carry_their_platform_shortcut(cx: &mut TestAppContext) {
    app_with_bindings(cx);
    cx.update(|cx| {
          assert_bound(cx, "cmd-q", &Quit);
          assert_bound(cx, "cmd-,", &OpenSettings);
          assert_bound(cx, "cmd-h", &HideApp);
          assert_bound(cx, "cmd-alt-h", &HideOthers);
          assert_bound(cx, "cmd-n", &NewWorkspace);
          assert_bound(cx, "cmd-w", &CloseWindow);
          assert_bound(cx, "cmd-m", &MinimizeWindow);
          assert_bound(cx, "cmd-shift-/", &KnotHelp);
      });
}

/// The Window menu's two openers, which unlike the items above are wired.
/// Report an Issue has no key equivalent: macOS gives the item none, so any key
/// Knot bound to it would be one taken from somewhere else.
#[gpui_kit::test]
fn report_an_issue_has_no_shortcut(cx: &mut TestAppContext) {
    app_with_bindings(cx);

    cx.update(|cx| {
          assert!(cx.all_action_names().contains(&ReportIssue.name()),
                  "ReportIssue is not a registered action");
          assert!(cx.key_bindings()
                    .borrow()
                    .bindings_for_action(&ReportIssue)
                    .next()
                    .is_none(),
                  "Report an Issue was given a key equivalent");
      });
}

#[gpui_kit::test]
fn the_window_menu_openers_carry_their_shortcuts(cx: &mut TestAppContext) {
    app_with_bindings(cx);
    cx.update(|cx| {
          assert_bound(cx, "cmd-alt-0", &OpenCommandCenter);
          assert_bound(cx, "cmd-0", &OpenWorkspaces);
      });
}

/// The Agents menu's items are Knot's own, so their keys come from the
/// Swift reference rather than from macOS - except where the reference
/// wants a key the platform has already spoken for. Two such: Close
/// Agent's cmd-w, which is Close Window here, leaving Remove Agent without
/// a shortcut rather than quietly given the destructive half of a very
/// common keystroke; and Fork Agent's cmd-f, which stays free for a find.
#[gpui_kit::test]
fn the_agents_menu_carries_the_reference_shortcuts(cx: &mut TestAppContext) {
    app_with_bindings(cx);
    cx.update(|cx| {
          assert_bound(cx, "cmd-shift-s", &AgentMenuNewShellCompanion);
          assert_bound(cx, "cmd-alt-f", &AgentMenuForkAgent);
          assert_bound(cx, "cmd-d", &AgentMenuDuplicateAgent);
          assert_bound(cx, "cmd-r", &AgentMenuRestartAgent);
          assert_bound(cx, "cmd-shift-r", &AgentMenuRestartWithNewConversation);
          assert_bound(cx, "cmd-w", &CloseWindow);
      });
    // Not an Agents item: cmd-f is the platform's find key, and it is the
    // conversation's find (#251). A text field's own `Search` keeps the key
    // inside the field and hands it up to the same find.
    cx.update(|cx| assert_bound(cx, "cmd-f", &crate::app_bootstrap::PanelFind));
    assert!(!agent_menu_key_bindings().iter().any(|binding| {
                                                 binding.action().partial_eq(&AgentMenuRemoveAgent)
                                             }),
            "Remove Agent must have no shortcut: cmd-w is Close Window here");
}

/// The Edit menu shows the standard text shortcuts because it points at
/// gpui's own text actions. Were it to point at placeholders of ours, these
/// keys would resolve to those instead - and, being context-less and added
/// later, ours would win the tie and cut, copy, paste and undo would stop
/// working in every text field.
///
/// macOS only. gpui binds these to `cmd-*` there and to `ctrl-c`, `ctrl-y`
/// and friends elsewhere, and the menu bar whose key equivalents they are
/// is AppKit's; the rule holds on every platform but the keystrokes that
/// express it do not, so only the Mac's are pinned.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_edit_menu_leaves_the_text_keys_with_gpui(cx: &mut TestAppContext) {
    app_with_bindings(cx);
    cx.update(|cx| {
          assert_bound(cx, "cmd-z", &input::Undo);
          assert_bound(cx, "cmd-shift-z", &input::Redo);
          assert_bound(cx, "cmd-x", &input::Cut);
          assert_bound(cx, "cmd-c", &input::Copy);
          assert_bound(cx, "cmd-v", &input::Paste);
      });
}

/// The View menu's items are the navigation shortcuts' own actions, so their
/// key equivalents are those shortcuts' defaults (`keybindings`).
#[gpui_kit::test]
fn the_view_menu_carries_the_navigation_shortcuts(cx: &mut TestAppContext) {
    app_with_bindings(cx);
    cx.update(|cx| {
          assert_bound(cx, "cmd-alt-o", &ToggleDashboard);
          assert_bound(cx, "cmd-alt-p", &TogglePullRequests);
          assert_bound(cx, "cmd-l", &FocusAgentInput);
          assert_bound(cx, "ctrl-cmd-down", &JumpToBottom);
          // Fixed, and cross-platform: ⌥⌘C on macOS, Ctrl+Shift+T elsewhere.
          assert_bound(cx,
                       crate::consts::COLLAPSE_ALL_CHORD,
                       &crate::app_bootstrap::CollapseAllToolCalls);
          // Edit > Recall Prompt (#561), fixed and cross-platform likewise.
          assert_bound(cx,
                       crate::consts::RECALL_PROMPT_CHORD,
                       &crate::app_bootstrap::RecallPrompt);
          assert_bound(cx, "cmd-alt-a", &ToggleArtifacts);
          assert_bound(cx, "cmd-2", &SelectAgent2);
          assert_bound(cx, "cmd-alt-3", &SelectWorkspace3);
      });
}

/// File > New Agent… carries the Swift reference's ⌘T, and with no workspace
/// window it has no handler: nothing registers it globally, so macOS draws the
/// item disabled.
#[gpui_kit::test]
fn new_agent_carries_the_reference_shortcut(cx: &mut TestAppContext) {
    app_with_bindings(cx);
    cx.update(|cx| {
          assert_bound(cx, "cmd-t", &NewAgent);
          assert!(!cx.is_action_available(&NewAgent));
      });
}

/// Help > Knot Help was a placeholder with no handler, so AppKit drew it
/// disabled (#517). It is handled app-wide now, and opens the help page.
#[gpui_kit::test]
fn knot_help_is_enabled_and_opens_the_help_page(cx: &mut TestAppContext) {
    app_with_bindings(cx);
    cx.update(|cx| {
          assert!(cx.is_action_available(&KnotHelp), "Knot Help is disabled");
          cx.dispatch_action(&KnotHelp);
      });
    assert_eq!(cx.opened_url().as_deref(),
               Some(crate::consts::KNOT_HELP_URL));
}

/// Knot > Check for Updates… (#9) sits directly after About Knot, has no
/// key equivalent, and is disabled while a check runs (`app-menu`).
#[gpui_kit::test]
fn check_for_updates_follows_about_with_no_shortcut(cx: &mut TestAppContext) {
    app_with_bindings(cx);
    cx.update(|cx| {
          crate::app_bootstrap::set_app_menus(&crate::menu_bar::MenuBarSnapshot::default(), cx);
          let menus = cx.get_menus().unwrap_or_default();
          let knot = menus.iter()
                          .find(|menu| menu.name == "Knot")
                          .expect("the Knot menu");
          let names: Vec<&str> =
              knot.items
                  .iter()
                  .filter_map(|item| match item {
                      gpui_kit::OwnedMenuItem::Action { name, .. } => Some(name.as_str()),
                      _ => None,
                  })
                  .collect();
          let check = knot_core::l10n::t("menu.app.check_for_updates");
          assert_eq!(names.get(1).copied(), Some(check.as_str()), "{names:?}");
          assert_eq!(names.first().copied(), Some("About Knot"));
          assert!(cx.key_bindings()
                    .borrow()
                    .bindings_for_action(&crate::app_bootstrap::CheckForUpdates)
                    .next()
                    .is_none(),
                  "Check for Updates… was given a key equivalent");
      });
}

#[gpui_kit::test]
fn check_for_updates_is_disabled_while_a_check_runs(cx: &mut TestAppContext) {
    app_with_bindings(cx);
    let disabled = |busy: bool, cx: &mut gpui_kit::App| {
        let snapshot = crate::menu_bar::MenuBarSnapshot { updates_busy: busy,
                                                          ..Default::default() };
        crate::app_bootstrap::set_app_menus(&snapshot, cx);
        let check = knot_core::l10n::t("menu.app.check_for_updates");
        cx.get_menus()
          .unwrap_or_default()
          .iter()
          .flat_map(|menu| menu.items.iter())
          .find_map(|item| match item {
              gpui_kit::OwnedMenuItem::Action { name, disabled, .. } if *name == check => {
                  Some(*disabled)
              }
              _ => None,
          })
          .expect("the item is in the bar")
    };
    cx.update(|cx| {
          assert!(disabled(true, cx));
          assert!(!disabled(false, cx));
      });
}
