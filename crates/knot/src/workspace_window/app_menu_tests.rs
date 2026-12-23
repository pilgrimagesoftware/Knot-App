//! The workspace window's in-window application menu (#662, #664): its
//! window-scoped items are enabled, because the window handles them on the
//! root the menu dispatches from, and F10's action has a handler there too.
//!
//! The counterpart, the same items disabled in the workspace manager, is in
//! `crate::tests::in_window_menu_window`.

use gpui_kit::TestAppContext;

use crate::app_bootstrap::FindFile;
use crate::app_bootstrap::NewAgent;
use crate::in_window_menu::OpenAppMenu;
use crate::in_window_menu::is_item_available;
use crate::keymap::SelectAgent1;
use crate::workspace_window::shortcuts_tests::{available, window_with_agents};

#[gpui_kit::test]
fn a_workspace_window_enables_its_own_items(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(1, cx);
    // Find File needs a selected agent.
    fixture.press(SelectAgent1);
    let root = fixture.view
                      .read_with(&fixture.window, |view, _| view.root_focus.clone());

    let menu_available =
        |action: &dyn gpui_kit::Action,
         fixture: &mut crate::workspace_window::shortcuts_tests::Fixture| {
            fixture.window
                   .update(|window, cx| is_item_available(action, Some(&root), window, cx))
        };
    assert!(menu_available(&NewAgent, &mut fixture),
            "New Agent is disabled");
    assert!(menu_available(&FindFile, &mut fixture),
            "Find File is disabled");
}

#[gpui_kit::test]
fn f10_has_a_handler_in_a_workspace_window(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(0, cx);
    assert!(available(&mut fixture, &OpenAppMenu));
}
