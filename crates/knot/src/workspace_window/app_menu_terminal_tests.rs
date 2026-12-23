//! F10 in a focused terminal pane stays with the terminal's program (#664).
//!
//! gpui-terminal's `TerminalView` intercepts keystrokes ahead of the app's
//! bindings and keeps every key it can encode, F10 included (`\x1b[21~`), so
//! htop and mc keep their F10. This pins that in Knot: a gpui-terminal bump
//! that started leaving F-keys to the app would fail here, not in users'
//! programs.
//!
//! The test binds F10 itself, so it runs on macOS too, where the fixed
//! binding is absent. The window's `OpenAppMenu` handler is seen through
//! what it does: it moves focus to the menu button's trigger.

use gpui_kit::Focusable;
use gpui_kit::KeyBinding;
use gpui_kit::TestAppContext;
use gpui_terminal::Error;
use gpui_terminal::PtyCommand;
use gpui_terminal::PtyTransport;
use gpui_terminal::TerminalBuilder;
use knot_core::LayoutMode;

use super::layout_test_support::Fixture;
use super::layout_test_support::Spec;
use super::layout_test_support::open_as;
use crate::in_window_menu::OpenAppMenu;

const ONE_PANE: Spec<'static> = Spec { agents:     &["A"],
                                       companions: &[],
                                       mode:       LayoutMode::Single,
                                       panes:      &["A"],
                                       focus:      0, };

/// A workspace window whose one agent shows a live `/bin/cat` terminal, with
/// F10 bound to [`OpenAppMenu`] on every platform.
fn window_with_terminal(cx: &mut TestAppContext) -> Fixture {
    // The PTY reads on its own thread; see `layout_hold_tests`.
    cx.executor().allow_parking();
    let mut f = open_as(&ONE_PANE, knot_core::agent_type::SHELL, cx);
    f.window
     .update(|_, cx| cx.bind_keys([KeyBinding::new("f10", OpenAppMenu, None)]));
    let id = f.id("A");
    f.store.lock().set_activated(id, true);
    let terminal = TerminalBuilder::new().connect(|sink| {
                                             PtyTransport::spawn(&PtyCommand::new("/bin/cat"), sink)
                                         })
                                         .map_err(|error: Error| error)
                                         .expect("a cat process on a pty");
    f.view.update_in(&mut f.window, |view, _, cx| {
              view.open_terminal_pane(id, terminal, cx);
              cx.notify();
          });
    f.window.run_until_parked();
    f
}

fn terminal_focused(f: &mut Fixture) -> bool {
    let id = f.id("A");
    let view = f.view.clone();
    f.window.update(|window, cx| {
                view.read(cx).terminal_panes[&id].view
                                                 .focus_handle(cx)
                                                 .is_focused(window)
            })
}

fn root_focused(f: &mut Fixture) -> bool {
    let view = f.view.clone();
    f.window
     .update(|window, cx| view.read(cx).root_focus.is_focused(window))
}

#[gpui_kit::test]
fn f10_in_a_focused_terminal_pane_goes_to_its_program(cx: &mut TestAppContext) {
    let mut f = window_with_terminal(cx);
    let id = f.id("A");
    let view = f.view.clone();
    f.window.update(|window, cx| {
                let handle = view.read(cx).terminal_panes[&id].view.focus_handle(cx);
                handle.focus(window, cx);
            });
    f.window.run_until_parked();
    assert!(terminal_focused(&mut f), "the terminal took focus");

    f.window.simulate_keystrokes("f10");

    assert!(terminal_focused(&mut f),
            "F10 opened the menu, moving focus to its button");
}

/// The control: away from the terminal, the same key reaches the handler,
/// so the test above would see a dispatch if there were one.
#[gpui_kit::test]
fn f10_outside_a_terminal_opens_the_menu(cx: &mut TestAppContext) {
    let mut f = window_with_terminal(cx);
    let view = f.view.clone();
    f.window.update(|window, cx| {
                let root = view.read(cx).root_focus.clone();
                root.focus(window, cx);
            });
    f.window.run_until_parked();
    assert!(root_focused(&mut f), "the root took focus");

    f.window.simulate_keystrokes("f10");

    assert!(!root_focused(&mut f),
            "F10 did not reach OpenAppMenu's handler");
}
