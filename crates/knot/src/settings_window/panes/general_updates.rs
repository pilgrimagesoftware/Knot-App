//! The General tab's Updates section (`settings-ui`: "Updates section"):
//! automatic checks on or off, and Check Now.

use gpui_kit::App;
use gpui_kit::Context;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::component::Disableable;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::switch::Switch;
use gpui_kit::div;

use crate::app_updates::{AppUpdates, Trigger};
use crate::settings_window::SettingsWindow;

impl SettingsWindow {
    /// After Notifications. Check Now runs whatever the switch says.
    pub(super) fn updates_group(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings_window = cx.entity();
        let auto_check = crate::settings_global::read(cx).auto_check_updates;
        let switch = Switch::new("auto-check-updates").checked(auto_check)
                                                      .on_click(move |checked, _, app| {
                                                          let checked = *checked;
                                                          settings_window.update(app, |view, cx| {
                                                              view.set_auto_check_updates(checked,
                                                                                          cx)
                                                          });
                                                      });
        let check_now =
            Button::new("check-for-updates-now").label(knot_core::l10n::t("settings.general.check_now"))
                                                .small()
                                                .disabled(!Self::check_now_enabled(cx))
                                                .on_click(|_, _, app| {
                                                    crate::app_updates::check_now(app, Trigger::User);
                                                });
        div().debug_selector(|| "general-updates".into())
             .child(crate::controls::group(knot_core::l10n::t("settings.general.updates"))
                        .child(Self::row(knot_core::l10n::t("settings.general.auto_check_updates"),
                                         switch))
                        .child(Self::row(String::new(), check_now)))
    }

    /// Saves the switch at once. The schedule reads the setting at each
    /// tick, so it takes effect without a restart.
    pub(in crate::settings_window) fn set_auto_check_updates(&mut self, checked: bool,
                                                             cx: &mut Context<Self>) {
        crate::settings_global::write(cx, |settings| settings.auto_check_updates = checked);
        self.persist(cx);
    }

    /// Check Now is disabled while a check runs.
    pub(in crate::settings_window) fn check_now_enabled(cx: &App) -> bool {
        !cx.try_global::<AppUpdates>().is_some_and(AppUpdates::busy)
    }
}

#[cfg(test)]
#[path = "general_updates/tests.rs"]
mod tests;
