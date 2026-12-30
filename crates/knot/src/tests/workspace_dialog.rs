//! The workspace name dialog answers Return and Escape, per
//! `workspace-manager-ui`'s spec.
//!
//! The keys reach the dialog host's `Confirm` and `Cancel` bindings only
//! because the focused `Input` propagates both: gpui-base binds `enter` and
//! `escape` in its `Input` key context, and its handlers call
//! `cx.propagate()` for a single-line field that does not set
//! `clean_on_escape`, which lets the dialog's own binding for the same
//! keystroke run next. That is a property of a dependency rather than of
//! this crate, so these tests drive real keystrokes through a real window
//! instead of calling the two dialog methods directly - a gpui-component
//! upgrade that stopped propagating would break the dialog silently, and
//! this is what would catch it.
//!
//! Open-ness is asked of the window rather than of a flag on the view: the
//! dialog is hosted by `Root`, so `has_active_dialog` is the only answer
//! that means it is actually on screen.

use std::sync::Arc;

use gpui_kit::Entity;
use gpui_kit::component::Root;
use gpui_kit::component::WindowExt;
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::input::InputState;
use gpui_kit::{AppContext, TestAppContext, VisualTestContext, WindowOptions};
use parking_lot::Mutex;
use uuid::Uuid;

use crate::tests::support::Slot;
use crate::tests::support::opened;
use crate::tests::workspace;
use crate::workspace_manager::WorkspaceManager;
use crate::workspace_manager::workspace_name_is_blank;

/// A manager wired to a throwaway settings file, so `persist` writes into
/// the temp directory rather than the developer's real config.
pub(super) fn manager(
    cx: &mut TestAppContext)
    -> (Arc<Mutex<knot_agents::AgentStore>>, VisualTestContext, Entity<WorkspaceManager>) {
    let dir = tempfile::tempdir().expect("failed to make a temp settings directory");
    let settings = knot_core::Settings::with_store_root(dir.path());
    // The directory must outlive the test; leaking the handle keeps the
    // path valid and leaves the files for the OS to reap.
    std::mem::forget(dir);

    let store = Arc::new(Mutex::new(knot_agents::AgentStore::new()));
    let messages = Arc::new(Mutex::new(knot_messaging::MessageStore::new()));

    let created = Slot::new();
    let created_slot = created.clone();
    let window = {
        let store = Arc::clone(&store);
        opened(cx.update(|cx| {
                     gpui_kit::init(cx);
                     crate::settings_global::install(settings.clone(), cx);
                     cx.open_window(WindowOptions::default(), move |window, cx| {
                           let name_input =
                               cx.new(|cx| {
                                     InputState::new(window, cx).placeholder("Workspace name")
                                 });
                           let view = cx.new(|cx| {
                                            let name_subscription =
                                         cx.subscribe(&name_input,
                                                      |_: &mut WorkspaceManager, _, event, cx| {
                                                          if matches!(event, InputEvent::Change) {
                                                              cx.notify();
                                                          }
                                                      });
                                            WorkspaceManager { store,
                                                 messages,
                                                 name_input,
                                                 workspace_dialog_id: None,
                                                 error: None,
                                                 _name_subscription: name_subscription,
                                                 drag: Default::default(),
                                                 root_focus: cx.focus_handle(),
                                                 app_menu:
                                                     crate::in_window_menu::AppMenuButton::new(cx) }
                                        });
                           created_slot.set(view.clone());
                           cx.new(|cx| Root::new(view, window, cx))
                       })
                 }),
               cx)
    };

    let manager = created.take();
    let cx = VisualTestContext::from_window(window.into(), cx);
    (store, cx, manager)
}

#[test]
fn a_blank_workspace_name_is_one_with_nothing_but_whitespace_in_it() {
    assert!(workspace_name_is_blank(""), "an empty name is blank");
    assert!(workspace_name_is_blank("   "), "spaces alone are blank");
    assert!(workspace_name_is_blank(" \t\n "),
            "any run of whitespace is blank");
    assert!(!workspace_name_is_blank("Knot"),
            "a typed name is not blank");
    assert!(!workspace_name_is_blank("  Knot  "),
            "surrounding whitespace does not make a name blank");
}

/// The strings the name and delete dialogs are built from, none of which
/// has a visible fallback: a missing key ships as the key itself, in a
/// window title or in the sentence asking whether to destroy a workspace.
#[test]
fn workspace_dialog_labels_resolve() {
    for key in ["workspace_manager.new_title",
                "workspace_manager.rename_title",
                "workspace_manager.create",
                "workspace_manager.save",
                "workspace_manager.cancel",
                "workspace_manager.delete_title",
                "workspace_manager.delete_body",
                "workspace_manager.this_workspace"]
    {
        assert_ne!(knot_core::l10n::t(key),
                   key,
                   "{key} is missing from the catalog");
    }
}

/// The confirmation names the workspace it is about to destroy, so the
/// interpolation has to land - `%{name}` reaching the screen literally
/// would be the tell.
#[test]
fn the_delete_confirmation_names_the_workspace() {
    let body = knot_core::l10n::t_with("workspace_manager.delete_body", &[("name", "Knot")]);
    assert!(body.contains("Knot"),
            "the delete body dropped the name: {body}");
    assert!(!body.contains("%{name}"),
            "the delete body left its placeholder unfilled: {body}");
}

/// Opening the dialog has to reach the `Root`, not just set a field: the
/// window draws it through the shared dialog layer now, so a dialog the
/// `Root` never heard about is a dialog nobody sees.
#[gpui_kit::test]
fn opening_the_name_dialog_puts_one_on_the_window(cx: &mut TestAppContext) {
    let (_store, mut cx, manager) = manager(cx);

    assert!(!dialog_is_open(&mut cx),
            "a dialog was open before anything asked for one");

    manager.update_in(&mut cx, |manager, window, cx| {
               manager.open_workspace_dialog(None, window, cx);
           });
    cx.run_until_parked();

    assert!(dialog_is_open(&mut cx),
            "opening the name dialog put nothing on the window");
}

#[gpui_kit::test]
fn escape_closes_the_workspace_dialog_and_creates_nothing(cx: &mut TestAppContext) {
    let (store, mut cx, manager) = manager(cx);

    let before = store.lock().workspaces().len();
    manager.update_in(&mut cx, |manager, window, cx| {
               manager.open_workspace_dialog(None, window, cx);
               manager.name_input.update(cx, |input, cx| {
                                     input.set_value("Discarded", window, cx);
                                 });
           });
    cx.run_until_parked();

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    assert!(!dialog_is_open(&mut cx),
            "escape left the workspace dialog open");
    assert_eq!(store.lock().workspaces().len(),
               before,
               "escape created a workspace");
}

#[gpui_kit::test]
fn return_creates_the_workspace_the_dialog_was_naming(cx: &mut TestAppContext) {
    let (store, mut cx, manager) = manager(cx);

    manager.update_in(&mut cx, |manager, window, cx| {
               manager.open_workspace_dialog(None, window, cx);
               manager.name_input.update(cx, |input, cx| {
                                     input.set_value("  Created  ", window, cx);
                                 });
           });
    cx.run_until_parked();

    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    assert!(!dialog_is_open(&mut cx),
            "return left the workspace dialog open");
    let names: Vec<String> = store.lock()
                                  .workspaces()
                                  .iter()
                                  .map(|workspace| workspace.name.clone())
                                  .collect();
    assert!(names.iter().any(|name| name == "Created"),
            "return created no workspace with the trimmed name, only {names:?}");
}

#[gpui_kit::test]
fn return_on_a_blank_name_does_nothing_at_all(cx: &mut TestAppContext) {
    let (store, mut cx, manager) = manager(cx);

    let before = store.lock().workspaces().len();
    manager.update_in(&mut cx, |manager, window, cx| {
               manager.open_workspace_dialog(None, window, cx);
               manager.name_input.update(cx, |input, cx| {
                                     input.set_value("   ", window, cx);
                                 });
           });
    cx.run_until_parked();

    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    assert!(dialog_is_open(&mut cx),
            "return on a blank name closed the dialog");
    assert_eq!(store.lock().workspaces().len(),
               before,
               "return on a blank name created a workspace");
    assert!(manager.read_with(&cx, |manager, _| manager.error.is_none()),
            "return on a blank name raised an error message");
}

#[gpui_kit::test]
fn the_same_two_keys_work_when_the_dialog_is_renaming(cx: &mut TestAppContext) {
    let (store, mut cx, manager) = manager(cx);

    let existing = workspace("Before");
    let id = existing.id;
    store.lock().add_workspace(existing);

    // Escape first: the rename is discarded and the old name stands.
    manager.update_in(&mut cx, |manager, window, cx| {
               manager.open_workspace_dialog(Some(id), window, cx);
               manager.name_input.update(cx, |input, cx| {
                                     input.set_value("Discarded", window, cx);
                                 });
           });
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(workspace_name(&store, id).as_deref(),
               Some("Before"),
               "escape applied the rename it should have discarded");

    // Then Return: the rename lands, through the same code path.
    manager.update_in(&mut cx, |manager, window, cx| {
               manager.open_workspace_dialog(Some(id), window, cx);
               manager.name_input.update(cx, |input, cx| {
                                     input.set_value("After", window, cx);
                                 });
           });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(workspace_name(&store, id).as_deref(),
               Some("After"),
               "return did not apply the rename");
    assert!(!dialog_is_open(&mut cx),
            "return left the rename dialog open");
}

/// Whether the window has a dialog on screen at all.
fn dialog_is_open(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, app| window.has_active_dialog(app))
}

fn workspace_name(store: &Arc<Mutex<knot_agents::AgentStore>>, id: Uuid) -> Option<String> {
    store.lock()
         .workspaces()
         .iter()
         .find(|workspace| workspace.id == id)
         .map(|workspace| workspace.name.clone())
}
