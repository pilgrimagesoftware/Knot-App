//! Who a keystroke answers for in a confirmation.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::AppContext;
use gpui_kit::Empty;
use gpui_kit::KeyUpEvent;
use gpui_kit::Keystroke;
use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;
use gpui_kit::WindowOptions;
use gpui_kit::component::Root;
use gpui_kit::component::WindowExt;
use gpui_kit::component::dialog::AlertDialog;

use super::ConfirmDestructive;
use crate::tests::support::opened;

/// Opens a dialog with the buttons `buttons` gives it, presses each of `keys`,
/// and reports whether it was confirmed and whether it is still open.
fn answered_by(buttons: fn(AlertDialog) -> AlertDialog, keys: &[&'static str],
               cx: &mut TestAppContext)
               -> (bool, bool) {
    let window = opened(cx.update(|cx| {
                              gpui_kit::init(cx);
                              cx.open_window(WindowOptions::default(), |window, cx| {
                                    let view = cx.new(|_| Empty);
                                    cx.new(|cx| Root::new(view, window, cx))
                                })
                          }),
                        cx);
    let mut window = VisualTestContext::from_window(window.into(), cx);
    let confirmed = Rc::new(Cell::new(false));
    let on_ok = Rc::clone(&confirmed);
    window.update(|window, cx| {
              window.open_alert_dialog(cx, move |alert, _, _| {
                        let on_ok = Rc::clone(&on_ok);
                        buttons(alert.title("Delete it?")).on_ok(move |_, _, _| {
                                                              on_ok.set(true);
                                                              true
                                                          })
                    });
          });
    window.run_until_parked();
    for key in keys {
        window.simulate_keystrokes(key);
        // A focused button answers when the key is released.
        window.simulate_event(KeyUpEvent { keystroke: Keystroke::parse(key).expect("a key"), });
        window.run_until_parked();
    }
    let open = window.update(|window, cx| window.has_active_dialog(cx));
    (confirmed.get(), open)
}

#[gpui_kit::test]
fn enter_cancels(cx: &mut TestAppContext) {
    assert_eq!(answered_by(AlertDialog::confirm_destructive, &["enter"], cx),
               (false, false));
}

/// The keyboard still reaches OK: it is the next stop after Cancel.
#[gpui_kit::test]
fn tab_then_enter_confirms(cx: &mut TestAppContext) {
    assert_eq!(answered_by(AlertDialog::confirm_destructive, &["tab", "enter"], cx),
               (true, false));
}

/// The milder confirmations use gpui-kit's own `confirm`, which focuses OK.
#[gpui_kit::test]
fn enter_confirms_an_ordinary_confirmation(cx: &mut TestAppContext) {
    assert_eq!(answered_by(AlertDialog::confirm, &["enter"], cx),
               (true, false));
}
