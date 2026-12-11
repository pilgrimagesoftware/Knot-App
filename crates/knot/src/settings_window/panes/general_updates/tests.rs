//! The General tab's Updates section (#9; `settings-ui`: "Updates
//! section"): after Notifications, on by default, saved at once, and Check
//! Now disabled while a check runs.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::AnyWindowHandle;
use gpui_kit::Entity;
use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;
use gpui_kit::component::Root;
use tempfile::TempDir;

use crate::settings_window::SettingsWindow;
use crate::settings_window::open_settings_window;

struct Fixture {
    window: VisualTestContext,
    view:   Entity<SettingsWindow>,
    dir:    TempDir,
}

/// A settings window on its default tab, General, over a fresh store.
fn general_tab(cx: &mut TestAppContext) -> Fixture {
    let dir = TempDir::new().expect("a temporary settings root");
    let handle: Rc<RefCell<Option<AnyWindowHandle>>> = Rc::new(RefCell::new(None));
    let (window, view) = cx.update(|cx| {
                               gpui_kit::init(cx);
                               let settings = knot_core::Settings::with_store_root(dir.path());
                               crate::settings_global::install(settings, cx);
                               open_settings_window(&handle, cx);
                               let window = handle.borrow().expect("the settings window opened");
                               let view = window.downcast::<Root>()
                                                .expect("a Root")
                                                .read(cx)
                                                .expect("open")
                                                .view()
                                                .clone()
                                                .downcast::<SettingsWindow>()
                                                .expect("the settings view");
                               (window, view)
                           });
    let window = VisualTestContext::from_window(window, cx);
    window.run_until_parked();
    Fixture { window, view, dir }
}

#[gpui_kit::test]
fn updates_follows_notifications(cx: &mut TestAppContext) {
    let mut fixture = general_tab(cx);

    let notifications = fixture.window
                               .debug_bounds("general-notifications")
                               .expect("the Notifications section is drawn");
    let updates = fixture.window
                         .debug_bounds("general-updates")
                         .expect("the Updates section is drawn");

    assert!(updates.top() >= notifications.bottom(),
            "Updates {updates:?} is below Notifications {notifications:?}");
}

#[gpui_kit::test]
fn automatic_checks_default_on_and_turning_them_off_saves_at_once(cx: &mut TestAppContext) {
    let mut fixture = general_tab(cx);
    assert!(fixture.window
                   .update(|_, cx| crate::settings_global::read(cx).auto_check_updates));

    let view = fixture.view.clone();
    fixture.window
           .update(|_, cx| view.update(cx, |view, cx| view.set_auto_check_updates(false, cx)));

    assert!(!fixture.window
                    .update(|_, cx| crate::settings_global::read(cx).auto_check_updates));
    let saved = knot_core::Settings::load_from_root(fixture.dir.path()).expect("the store loads");
    assert!(!saved.auto_check_updates,
            "saved without closing the window");
}

#[gpui_kit::test]
fn check_now_is_disabled_while_a_check_runs(cx: &mut TestAppContext) {
    let mut fixture = general_tab(cx);
    assert!(fixture.window
                   .update(|_, cx| SettingsWindow::check_now_enabled(cx)));

    fixture.window
           .update(|_, cx| crate::app_updates::start_checking_for_test(cx));

    assert!(!fixture.window
                    .update(|_, cx| SettingsWindow::check_now_enabled(cx)));
}
