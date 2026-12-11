//! What the update window draws: the headline, versions and date, the
//! security advisories, the Homebrew command, and the choices, anchored
//! bottom-right.

use gpui_kit::Context;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::Render;
use gpui_kit::Styled;
use gpui_kit::Window;
use gpui_kit::base::StyledExt;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::div;
use gpui_kit::prelude::FluentBuilder;

use super::content::{Choice, content};
use super::window::UpdateWindow;
use crate::app_updates::AppUpdates;
use crate::consts::BREW_UPGRADE_COMMAND;

impl UpdateWindow {
    fn choice_button(choice: Choice, release_page: &str) -> Button {
        let (id, key) = match choice {
            Choice::Install => ("update-install", "update_window.install"),
            Choice::Restart => ("update-restart", "update_window.restart"),
            Choice::Download => ("update-download", "update_window.download"),
            Choice::OpenReleasePage => ("update-release-page", "update_window.open_release_page"),
            Choice::RemindLater => ("update-remind-later", "update_window.remind_later"),
            Choice::Skip => ("update-skip", "update_window.skip"),
            Choice::Close => ("update-close", "update_window.close"),
        };
        let button = Button::new(id).label(knot_core::l10n::t(key));
        let release_page = release_page.to_owned();
        match choice {
            Choice::Install => {
                button.primary()
                      .on_click(|_, _, app| crate::app_updates::prepare_install(app))
            }
            Choice::Restart => {
                button.primary()
                      .on_click(|_, _, app| crate::app_updates::install_and_restart(app))
            }
            Choice::Download | Choice::OpenReleasePage => {
                button.primary()
                      .on_click(move |_, _, app| app.open_url(&release_page))
            }
            Choice::RemindLater | Choice::Close => {
                button.on_click(|_, window: &mut Window, _| window.remove_window())
            }
            Choice::Skip => button.on_click(|_, window: &mut Window, app| {
                                      UpdateWindow::skip_offered(app);
                                      window.remove_window();
                                  }),
        }
    }
}

impl Render for UpdateWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if window.focused(cx).is_none() {
            window.focus(&self.focus.clone(), cx);
        }
        let Some(updates) = cx.try_global::<AppUpdates>()
        else {
            return v_flex().track_focus(&self.focus);
        };
        let content = content(updates);
        let muted = cx.theme().muted_foreground;
        v_flex().track_focus(&self.focus)
                .on_key_down(cx.listener(|_, event: &gpui_kit::KeyDownEvent, window, _| {
                    if event.keystroke.key == "escape" {
                        window.remove_window();
                    }
                }))
                .size_full()
                .p_6()
                .gap_3()
                .bg(cx.theme().background)
                .child(v_flex().flex_1()
                               .min_h_0()
                               .gap_2()
                               .child(div().debug_selector(|| "update-headline".into())
                                           .text_lg()
                                           .font_semibold()
                                           .when(content.security, |headline| {
                                               headline.text_color(cx.theme().danger)
                                           })
                                           .child(content.headline.clone()))
                               .children(content.details
                                                .iter()
                                                .map(|line| div().text_sm().text_color(muted).child(line.clone())))
                               .when(!content.advisories.is_empty(), |column| {
                                   column.child(v_flex().debug_selector(|| "update-advisories".into())
                                                        .gap_1()
                                                        .child(div().text_sm()
                                                                    .text_color(cx.theme().danger)
                                                                    .child(knot_core::l10n::t("update_window.security_label")))
                                                        .children(content.advisories.iter().map(|id| {
                                                            div().text_sm()
                                                                 .font_family(cx.theme().mono_font_family.clone())
                                                                 .child(id.clone())
                                                        })))
                               })
                               .when_some(content.notes_url.clone(), |column, url| {
                                   column.child(div().child(Button::new("update-release-notes").label(knot_core::l10n::t("update_window.release_notes"))
                                                                                                .link()
                                                                                                .small()
                                                                                                .on_click(move |_, _, app| app.open_url(&url))))
                               })
                               .when(content.brew_command, |column| {
                                   column.child(v_flex().debug_selector(|| "update-brew-command".into())
                                                        .gap_1()
                                                        .child(div().text_sm()
                                                                    .text_color(muted)
                                                                    .child(knot_core::l10n::t("update_window.brew_hint")))
                                                        .child(h_flex().gap_2()
                                                                       .items_center()
                                                                       .child(div().min_w_0()
                                                                                   .px_2()
                                                                                   .py_1()
                                                                                   .rounded_md()
                                                                                   .bg(cx.theme().muted)
                                                                                   .font_family(cx.theme().mono_font_family.clone())
                                                                                   .text_sm()
                                                                                   .child(BREW_UPGRADE_COMMAND))
                                                                       .child(Button::new("update-copy-command").label(knot_core::l10n::t("update_window.copy_command"))
                                                                                                                .small()
                                                                                                                .on_click(|_, _, app| {
                                                                                                                    app.write_to_clipboard(gpui_kit::ClipboardItem::new_string(BREW_UPGRADE_COMMAND.to_owned()));
                                                                                                                }))))
                               }))
                .child(h_flex().flex_shrink_0()
                               .justify_end()
                               .gap_2()
                               .children(content.choices
                                                .iter()
                                                .rev()
                                                .map(|choice| Self::choice_button(*choice, &content.release_page))))
    }
}
