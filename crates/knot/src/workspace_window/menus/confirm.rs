//! The confirmation step in front of a destructive action: one alert dialog,
//! deferred, then the action.

use gpui_kit::App;
use gpui_kit::SharedString;
use gpui_kit::Window;
use gpui_kit::component::WindowExt;

use crate::controls::ConfirmDestructive;

/// Asks the user to confirm, and runs `on_confirm` if they do.
///
/// Deferred rather than opened inline because a `PopupMenu` dismisses
/// itself after running a handler and takes an inline dialog down with it -
/// which is why both menus' confirming items were written this way, four
/// times over, differing only in the two strings and the action.
pub(in crate::workspace_window) fn confirm_then(window: &mut Window, app: &mut App,
                                                title: impl Into<SharedString>,
                                                description: impl Into<SharedString>,
                                                on_confirm: impl Fn(&mut App) + Clone + 'static) {
    confirm_then_in_window(window, app, title, description, move |_, app| {
        on_confirm(app);
    });
}

/// [`confirm_then`] for an action that needs the window it was confirmed
/// in - to push or close a toast, say. The dialog's own `on_ok` already runs
/// inside that window's update, so this hands it over rather than making the
/// action re-enter the window, which gpui refuses.
pub(in crate::workspace_window) fn confirm_then_in_window(window: &mut Window, app: &mut App,
                                                          title: impl Into<SharedString>,
                                                          description: impl Into<SharedString>,
                                                          on_confirm: impl Fn(&mut Window, &mut App)
                                                          + Clone
                                                          + 'static) {
    let title = title.into();
    let description = description.into();
    window.defer(app, move |window, app| {
              window.open_alert_dialog(app, move |alert, _, _| {
                        let on_confirm = on_confirm.clone();
                        alert.title(title.clone())
                             .description(description.clone())
                             .confirm_destructive()
                             .on_ok(move |_, window, app| {
                                 on_confirm(window, app);
                                 true
                             })
                    });
          });
}
