//! The settings window's Keyboard tab (`keybindings`: "Customizing the
//! shortcuts" and "A customization cannot break other shortcuts"), driven
//! through the pane's own edit paths on a real settings window.
//!
//! Every `Settings` here is rooted at a temporary directory: each accepted
//! edit persists the preferences document, and a `Settings::default()` would
//! write over the developer's own.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::Root;
use gpui_kit::{
    Action, AnyWindowHandle, App, Entity, Keystroke, TestAppContext, VisualTestContext,
};
use parking_lot::Mutex;
use tempfile::TempDir;

use crate::app_bootstrap::install_actions_and_keys;
use crate::keymap::*;
use crate::settings_window::SettingsWindow;
use crate::settings_window::open_settings_window;

struct Fixture {
    window: AnyWindowHandle,
    view:   Entity<SettingsWindow>,
    dir:    TempDir,
}

fn settings_window(cx: &mut TestAppContext) -> Fixture {
    let dir = TempDir::new().expect("a temporary settings root");
    let store = Arc::new(Mutex::new(knot_agents::AgentStore::new()));
    let handle: Rc<RefCell<Option<AnyWindowHandle>>> = Rc::new(RefCell::new(None));
    let (window, view) = cx.update(|cx| {
                               gpui_kit::init(cx);
                               let settings = knot_core::Settings::with_store_root(dir.path());
                               crate::settings_global::install(settings.clone(), cx);
                               install_actions_and_keys(&settings, Arc::clone(&store), cx);
                               open_settings_window(&handle, cx);
                               let window = handle.borrow().expect("the settings window opened");
                               let view = window.downcast::<Root>()
                                                .expect("the settings window's root is a Root")
                                                .read(cx)
                                                .expect("the settings window is open")
                                                .view()
                                                .clone()
                                                .downcast::<SettingsWindow>()
                                                .expect("the Root holds the settings view");
                               (window, view)
                           });
    Fixture { window, view, dir }
}

fn keystroke(source: &'static str) -> Keystroke {
    Keystroke::parse(source).expect("the test named an unparsable keystroke")
}

fn record(fixture: &Fixture, shortcut: Shortcut, pressed: &'static str, cx: &mut TestAppContext) {
    cx.update(|cx| {
          fixture.view.update(cx, |view, cx| {
                          view.start_recording(shortcut, cx);
                          view.finish_recording(&keystroke(pressed), cx);
                      });
      });
}

fn top_action_is(cx: &App, pressed: &'static str, expected: &dyn Action) -> bool {
    cx.all_bindings_for_input(&[keystroke(pressed)])
      .first()
      .is_some_and(|binding| binding.action().partial_eq(expected))
}

/// Whether some document under the store root now holds `needle`.
fn persisted(dir: &TempDir, needle: &str) -> bool {
    walk(dir.path()).iter()
                    .filter_map(|path| std::fs::read_to_string(path).ok())
                    .any(|text| text.contains(needle))
}

fn walk(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        }
        else {
            out.push(path);
        }
    }
    out
}

#[gpui_kit::test]
fn a_recorded_chord_is_stored_and_takes_over_the_shortcut(cx: &mut TestAppContext) {
    let fixture = settings_window(cx);
    record(&fixture, Shortcut::FocusAgentInput, "ctrl-cmd-i", cx);
    cx.update(|cx| {
          assert_eq!(crate::settings_global::read(cx).keybindings
                                                     .focus_input
                                                     .as_deref(),
                     Some("ctrl-cmd-i"));
          assert!(top_action_is(cx, "ctrl-cmd-i", &FocusAgentInput));
          assert!(!top_action_is(cx, "cmd-l", &FocusAgentInput),
                  "the old chord still fires");
      });
    assert!(persisted(&fixture.dir, "ctrl-cmd-i"),
            "the change was not written");
}

/// A menu item's key equivalent is read from the keymap when the bar is
/// built, so a rebinding shows in the View menu only if the bar is rebuilt
/// after the keymap changes (`app-menu`). The bar is emptied first, so a View
/// menu afterwards can only come from that rebuild.
#[gpui_kit::test]
fn a_rebinding_rebuilds_the_menu_bar(cx: &mut TestAppContext) {
    let fixture = settings_window(cx);
    cx.update(|cx| cx.set_menus(Vec::<gpui_kit::Menu>::new()));
    record(&fixture, Shortcut::FocusAgentInput, "ctrl-cmd-i", cx);
    cx.update(|cx| {
          assert!(top_action_is(cx, "ctrl-cmd-i", &FocusAgentInput));
          let menus = cx.get_menus().unwrap_or_default();
          let view = menus.iter()
                          .find(|menu| menu.name == "View")
                          .expect("the bar was rebuilt after the rebinding");
          let focus = knot_core::l10n::t("menu.view.focus_agent_input");
          assert!(view.items.iter().any(|item| matches!(item,
                      gpui_kit::OwnedMenuItem::Action { name, .. } if *name == focus)));
      });
}

#[gpui_kit::test]
fn escape_cancels_a_recording(cx: &mut TestAppContext) {
    let fixture = settings_window(cx);
    record(&fixture, Shortcut::FocusAgentInput, "escape", cx);
    cx.update(|cx| {
          assert_eq!(crate::settings_global::read(cx).keybindings.focus_input,
                     None);
          assert!(top_action_is(cx, "cmd-l", &FocusAgentInput));
          assert_eq!(fixture.view.read(cx).keyboard_state().recording,
                     None,
                     "the recorder stays armed");
      });
}

#[gpui_kit::test]
fn a_conflicting_chord_is_refused_with_the_holders_name(cx: &mut TestAppContext) {
    let fixture = settings_window(cx);
    record(&fixture, Shortcut::ToggleDashboard, "cmd-w", cx);
    cx.update(|cx| {
          let rejection = fixture.view.read(cx).keyboard_state().rejection.clone();
          let (shortcut, message) = rejection.expect("the edit should have been refused");
          assert_eq!(shortcut, Shortcut::ToggleDashboard);
          assert!(message.contains(&knot_core::l10n::t("keymap.fixed.close_window")),
                  "{message}");
          assert_eq!(crate::settings_global::read(cx).keybindings
                                                     .toggle_dashboard,
                     None);
          assert!(top_action_is(cx, "cmd-alt-o", &ToggleDashboard));
      });
}

#[gpui_kit::test]
fn resetting_puts_the_default_back(cx: &mut TestAppContext) {
    let fixture = settings_window(cx);
    record(&fixture, Shortcut::ToggleDashboard, "ctrl-cmd-b", cx);
    cx.update(|cx| {
          fixture.view.update(cx, |view, cx| {
                          view.reset_keybinding(Shortcut::ToggleDashboard, cx)
                      });
          assert_eq!(crate::settings_global::read(cx).keybindings
                                                     .toggle_dashboard,
                     None);
          assert!(top_action_is(cx, "cmd-alt-o", &ToggleDashboard));
          assert!(!top_action_is(cx, "ctrl-cmd-b", &ToggleDashboard));
      });
}

#[gpui_kit::test]
fn toggling_a_family_modifier_moves_all_nine(cx: &mut TestAppContext) {
    let fixture = settings_window(cx);
    cx.update(|cx| {
          // ⌘ to ⌃⌘ ...
          fixture.view.update(cx, |view, cx| {
                          view.toggle_family_modifier(Shortcut::SelectAgent,
                                                      |m| m.control = !m.control,
                                                      cx);
                      });
          assert!(top_action_is(cx, "ctrl-cmd-2", &SelectAgent2));
          assert!(!top_action_is(cx, "cmd-2", &SelectAgent2));
          // ... and dropping ⌘ from that leaves ⌃ alone, which is allowed.
          fixture.view.update(cx, |view, cx| {
                          view.toggle_family_modifier(Shortcut::SelectAgent,
                                                      |m| m.command = !m.command,
                                                      cx);
                      });
          assert!(top_action_is(cx, "ctrl-9", &SelectAgent9));
      });
}

/// The tab's shortcut list is on screen and can be used, and the tab fits
/// its window (#222).
///
/// It is clicked rather than measured: the list used to fill its parent from
/// inside a `GroupBox`, whose content never stretches, so it got no height.
/// Its rows were still laid out - they had bounds, at the right place - but
/// the region showing them was empty, and a click there reached nothing.
#[gpui_kit::test]
fn the_keyboard_tab_lists_its_shortcuts_where_they_can_be_clicked(cx: &mut TestAppContext) {
    let fixture = settings_window(cx);
    cx.update(|cx| {
          fixture.view.update(cx, |view, cx| {
                          view.select_tab(crate::settings_window::SettingsTab::Keyboard, cx);
                      });
      });
    let mut window = VisualTestContext::from_window(fixture.window, cx);
    window.run_until_parked();
    let rows = window.debug_bounds("keyboard-shortcuts-rows")
                     .expect("the shortcut list is drawn");
    let height = window.update(|window, _| window.viewport_size().height);
    assert!(rows.top() < height, "the list starts below the window");

    // The first row is the workspace family; its first control is the ⌃
    // toggle, just past the label column and the row's gap.
    let before = window.update(|_, cx| {
                     SettingsWindow::resolved_keybindings(cx).modifiers(Shortcut::SelectWorkspace)
                 })
                 .expect("the workspace family has modifiers");
    let toggle = gpui_kit::point(rows.left() + gpui_kit::px(SettingsWindow::LABEL_WIDTH + 24.),
                                 rows.top() + gpui_kit::px(12.));
    window.simulate_click(toggle, gpui_kit::Modifiers::default());
    window.run_until_parked();
    let after = window.update(|_, cx| {
                    SettingsWindow::resolved_keybindings(cx).modifiers(Shortcut::SelectWorkspace)
                })
                .expect("the workspace family has modifiers");
    assert_ne!(after.control, before.control,
               "the first row's ⌃ toggle was not reachable");

    // The list is capped so the whole tab fits its window: Restore Defaults
    // below the list stays inside the body rather than clipped by it.
    let body = window.debug_bounds("settings-body")
                     .expect("the settings body is drawn");
    let restore = window.debug_bounds("keyboard-restore-defaults-row")
                        .expect("Restore Defaults is drawn");
    assert!(restore.bottom() <= body.bottom(),
            "Restore Defaults is clipped: {restore:?} past {body:?}");
}

/// The recorder's interception, end to end: a real key press reaches the
/// armed recorder through the app's keystroke interceptor, not through a
/// call the test makes, and disarms it.
#[gpui_kit::test]
fn an_armed_recorder_takes_the_next_key_press(cx: &mut TestAppContext) {
    let fixture = settings_window(cx);
    cx.update(|cx| {
          fixture.view.update(cx, |view, cx| {
                          view.start_recording(Shortcut::FocusAgentInput, cx)
                      });
      });
    let mut window = VisualTestContext::from_window(fixture.window, cx);
    window.simulate_keystrokes("ctrl-cmd-j");
    window.run_until_parked();
    cx.update(|cx| {
          assert_eq!(crate::settings_global::read(cx).keybindings
                                                     .focus_input
                                                     .as_deref(),
                     Some("ctrl-cmd-j"));
          assert_eq!(fixture.view.read(cx).keyboard_state().recording, None);
      });
}

/// `keybindings`' "Customized key" for Insert Prompt: it is listed on the
/// Keyboard tab like the others, and rebinding it moves the shortcut.
#[gpui_kit::test]
fn insert_prompt_can_be_rebound(cx: &mut TestAppContext) {
    let fixture = settings_window(cx);
    cx.update(|cx| assert!(top_action_is(cx, "cmd-alt-i", &InsertPrompt)));

    record(&fixture, Shortcut::InsertPrompt, "ctrl-cmd-p", cx);

    cx.update(|cx| {
          assert_eq!(crate::settings_global::read(cx).keybindings
                                                     .insert_prompt
                                                     .as_deref(),
                     Some("ctrl-cmd-p"));
          assert!(top_action_is(cx, "ctrl-cmd-p", &InsertPrompt));
          assert!(!top_action_is(cx, "cmd-alt-i", &InsertPrompt),
                  "the default chord still fires");
      });
    assert!(persisted(&fixture.dir, "insertPrompt"),
            "the change was not written");
}
