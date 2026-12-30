//! The About window entity and how it is opened: the action handler, and
//! the state the render tree reads.
//!
//! What it draws lives in `super::pane`.

use gpui_kit::App;
use gpui_kit::AppContext;
use gpui_kit::Context;
use gpui_kit::Styled;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Root;

use crate::app_support::observe_system_appearance;
use crate::window_options::about_window_options;
use crate::window_registry::WindowKey;
use crate::window_registry::activate_or_open;

/// Registers the `AboutKnot` handler. `run` and the window tests both
/// register through here, so the tests exercise the wiring the app installs.
///
/// `title_font` is the user's title font family (`Settings::title_font_name`,
/// Manrope by default), which every line but the app name is set in - the app
/// name keeps the app-wide UI font, the same split the workspace window makes.
/// It is snapshotted at registration.
pub(crate) fn register_about_action(title_font: gpui_kit::SharedString, cx: &mut App) {
    cx.on_action(move |_: &crate::app_bootstrap::AboutKnot, cx| {
          open_about_window(title_font.clone(), cx);
      });
}

/// Raises the open About window, or opens one.
fn open_about_window(title_font: gpui_kit::SharedString, cx: &mut App) {
    activate_or_open(WindowKey::About, cx, |cx| {
        cx.open_window(about_window_options(cx), |window, cx| {
              // Every window tracks the OS appearance, so a light/dark flip
              // re-resolves the system palette and repaints (#481).
              observe_system_appearance(window);
              let view = cx.new(|cx| AboutWindow::new(title_font, cx));
              cx.new(|cx| Root::new(view, window, cx).bg(cx.theme().background))
          })
    });
}

pub(super) struct AboutWindow {
    /// Focused on first render so the window has a key target for `Escape`.
    /// A window with nothing focused never sees the key event at all.
    pub(super) focus:      gpui_kit::FocusHandle,
    /// See `register_about_action`.
    pub(super) title_font: gpui_kit::SharedString,
}

impl AboutWindow {
    fn new(title_font: gpui_kit::SharedString, cx: &mut Context<Self>) -> Self {
        Self { focus: cx.focus_handle(),
               title_font }
    }
}
