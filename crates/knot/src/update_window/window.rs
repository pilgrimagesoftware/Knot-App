//! The update window entity and how it opens: one instance, raised again if
//! open, repainted whenever the updater's state changes.

use gpui_kit::AnyWindowHandle;
use gpui_kit::App;
use gpui_kit::AppContext;
use gpui_kit::Context;
use gpui_kit::Global;
use gpui_kit::Styled;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Root;
use knot_update::Decision;

use crate::app_support::observe_system_appearance;
use crate::app_updates::{AppUpdates, Trigger, UpdateState};
use crate::window_options::update_window_options;

/// The open update window, if any.
#[derive(Default)]
struct UpdateWindowHandle(Option<AnyWindowHandle>);

impl Global for UpdateWindowHandle {}

/// Knot > Check for Updates… and Settings' Check Now: check now and show
/// the window, which follows the check to its result.
pub(crate) fn check_and_show(cx: &mut App) {
    crate::app_updates::check_now(cx, Trigger::User);
    open(cx);
}

/// Raises the open update window, or opens one. A closed window fails its
/// update, as with the About window, so no close observer is needed.
pub(crate) fn open(cx: &mut App) {
    if let Some(existing) = cx.try_global::<UpdateWindowHandle>()
                              .and_then(|handle| handle.0)
       && existing.update(cx, |_, window, _| window.activate_window())
                  .is_ok()
    {
        return;
    }
    match cx.open_window(update_window_options(cx), |window, cx| {
                observe_system_appearance(window);
                let view = cx.new(UpdateWindow::new);
                cx.new(|cx| Root::new(view, window, cx).bg(cx.theme().background))
            }) {
        Ok(window) => cx.set_global(UpdateWindowHandle(Some(window.into()))),
        Err(error) => {
            crate::app_updates::log_line(format_args!("could not open the update window: {error}"));
        }
    }
}

pub(super) struct UpdateWindow {
    pub(super) focus: gpui_kit::FocusHandle,
    _observation:     gpui_kit::Subscription,
}

impl UpdateWindow {
    fn new(cx: &mut Context<Self>) -> Self {
        Self { focus:        cx.focus_handle(),
               _observation: cx.observe_global::<AppUpdates>(|_, cx| cx.notify()), }
    }

    /// Skip This Version for the version on offer. Refused for a security
    /// update, which the window never offers to skip either.
    pub(super) fn skip_offered(cx: &mut App) {
        let version = cx.try_global::<AppUpdates>()
                        .and_then(|updates| match updates.state() {
                            UpdateState::Available(checked) => match &checked.decision {
                                Decision::Available(offer) if !offer.is_security() => {
                                    Some(offer.version.clone())
                                }
                                _ => None,
                            },
                            _ => None,
                        });
        if let Some(version) = version {
            crate::app_updates::skip_version(cx, &version);
        }
    }
}
