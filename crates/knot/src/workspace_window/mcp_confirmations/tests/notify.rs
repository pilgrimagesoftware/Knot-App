//! The desktop notification for a request that is waiting.

use gpui_kit::TestAppContext;

use super::{queued, shown};

/// Shows a queued request with the window active or not, and counts the
/// notifications that raised.
fn notifications_raised(active: bool, cx: &mut TestAppContext) -> usize {
    let (mut fixture, _queue, _answered) = queued(cx);
    // The test platform records notifications only for a named app.
    cx.update(|cx| cx.set_app_identity("com.example.knot-tests", "Knot"));
    if active {
        fixture.window.update(|window, _| window.activate_window());
    }
    else {
        fixture.window.deactivate_window();
    }
    fixture.window.run_until_parked();
    assert_eq!(fixture.window.update(|window, _| window.is_window_active()),
               active);
    let before = cx.shown_system_notifications().len();

    assert!(shown(&mut fixture));

    cx.shown_system_notifications().len() - before
}

#[gpui_kit::test]
fn a_request_in_an_inactive_window_notifies(cx: &mut TestAppContext) {
    assert_eq!(notifications_raised(false, cx), 1);
}

#[gpui_kit::test]
fn a_request_in_the_active_window_does_not_notify(cx: &mut TestAppContext) {
    assert_eq!(notifications_raised(true, cx), 0);
}
