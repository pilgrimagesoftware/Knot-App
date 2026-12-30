//! The git panel's commit window is themed like every other window.
//!
//! `Root` is what applies the theme's text colour and UI font to a window's
//! contents. The commit window once returned its view unwrapped, and drew its
//! title and message black in the dark theme, with GPUI's default font on its
//! buttons.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;
use gpui_kit::component::Root;
use tempfile::TempDir;

use crate::commit_window::{CommitWindow, open_commit_window};

#[gpui_kit::test]
fn the_commit_window_is_wrapped_in_root(cx: &mut TestAppContext) {
    let dir = TempDir::new().expect("a temporary settings root");
    cx.update(|cx| {
          gpui_kit::init(cx);
          crate::settings_global::install(knot_core::Settings::with_store_root(dir.path()), cx);
          open_commit_window(|_, _, _, _| {}, cx);
      });
    cx.run_until_parked();

    cx.update(|cx| {
          let window = cx.windows()
                         .into_iter()
                         .next()
                         .expect("the commit window opened");
          let root = window.downcast::<Root>()
                           .expect("the commit window's root is a Root");
          let holds_commit_view = root.read(cx)
                                      .expect("the commit window is open")
                                      .view()
                                      .clone()
                                      .downcast::<CommitWindow>()
                                      .is_ok();
          assert!(holds_commit_view, "the Root holds the commit view");
      });
}

/// A commit message is multi-line: Return and Shift+Return both start a new
/// line in it, and only Cmd+Return (Ctrl elsewhere) commits.
#[gpui_kit::test]
fn return_and_shift_return_add_a_line_to_the_message(cx: &mut TestAppContext) {
    let dir = TempDir::new().expect("a temporary settings root");
    let messages = Rc::new(RefCell::new(Vec::new()));
    let received = Rc::clone(&messages);
    cx.update(|cx| {
          gpui_kit::init(cx);
          crate::settings_global::install(knot_core::Settings::with_store_root(dir.path()), cx);
          open_commit_window(move |text, _, _, _| received.borrow_mut().push(text), cx);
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
