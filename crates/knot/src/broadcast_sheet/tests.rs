//! The broadcast field's Return keys.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;
use tempfile::TempDir;

use super::open_broadcast_sheet;

/// A broadcast is multi-line: Return and Shift+Return both start a new line
/// in it, and only Cmd+Return (Ctrl elsewhere) sends.
#[gpui_kit::test]
fn return_and_shift_return_add_a_line_to_the_message(cx: &mut TestAppContext) {
    let dir = TempDir::new().expect("a temporary settings root");
    let messages = Rc::new(RefCell::new(Vec::new()));
    let received = Rc::clone(&messages);
    cx.update(|cx| {
          gpui_kit::init(cx);
          crate::settings_global::install(knot_core::Settings::with_store_root(dir.path()), cx);
          open_broadcast_sheet(move |text, _, _| received.borrow_mut().push(text), cx);
      });
    cx.run_until_parked();
    let handle = cx.update(|cx| *cx.windows().first().expect("the window opened"));
    let mut window = VisualTestContext::from_window(handle, cx);

    window.simulate_input("one");
    window.simulate_keystrokes("shift-enter");
    window.simulate_input("two");
    window.simulate_keystrokes("enter");
    window.simulate_input("three");
    assert!(messages.borrow().is_empty());

    window.simulate_keystrokes("secondary-enter");
    assert_eq!(*messages.borrow(), ["one\ntwo\nthree"]);
}
