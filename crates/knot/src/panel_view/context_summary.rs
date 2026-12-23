//! A compaction summary's entry (#610): one line naming what it is, which
//! opens to the summary below it.
//!
//! The opened summary is drawn as a reply is (#663): Markdown through a
//! `TextView`, so it can be selected, and find paints and reveals its
//! matches the same way. A copy control beside the line copies the whole
//! summary, as a prompt's does.
//!
//! The control is a `Button`, not a clickable row as a tool call's header is,
//! so it is a tab stop and Enter or Space toggles it: a summary can run to
//! pages, and the keyboard has to be able to get past it or into it.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "A context summary is
//! collapsed".

use std::rc::Rc;

use gpui_kit::ClickEvent;
use gpui_kit::ClipboardItem;
use gpui_kit::Entity;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::Styled;
use gpui_kit::assets::IconName;
use gpui_kit::base::h_flex;
use gpui_kit::base::v_flex;
use gpui_kit::component::Sizable;
use gpui_kit::component::WindowExt;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::text::TextViewState;
use gpui_kit::div;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::rgb;

use crate::panel_view::style::MUTED;
use crate::panel_view::style::PanelStyle;
use crate::panel_view::tool_call::disclosure_icon;

/// One summary's render inputs.
pub(super) struct ContextSummaryRow<'a> {
    /// The summary, without the framing written for the model.
    pub(super) text:      &'a str,
    /// Its message index: the toggle's key and the element's id.
    pub(super) index:     usize,
    pub(super) expanded:  bool,
    pub(super) on_toggle: Rc<dyn Fn(usize)>,
    /// The opened summary's Markdown state, kept by the pane's `PanelList`
    /// as a reply's is (#246). `None` draws it from element state instead.
    pub(super) markdown:  Option<Entity<TextViewState>>,
}

/// The l10n key for the toggle's tooltip in either state.
pub(super) fn toggle_tooltip_key(expanded: bool) -> &'static str {
    if expanded {
        "panel.context_summary.hide"
    }
    else {
        "panel.context_summary.show"
    }
}

pub(super) fn render_context_summary(row: ContextSummaryRow<'_>, style: &PanelStyle)
                                     -> impl IntoElement {
    let ContextSummaryRow { text,
                            index,
                            expanded,
                            on_toggle,
                            markdown, } = row;
    let toggle = Button::new(("panel-context-summary", index as u64))
        .icon(disclosure_icon(!expanded))
        .label(knot_core::l10n::t("panel.context_summary.title"))
        .tooltip(knot_core::l10n::t(toggle_tooltip_key(expanded)))
        .ghost()
        .xsmall()
        .text_color(rgb(MUTED))
        .debug_selector(move || format!("panel-context-summary-{index}"))
        .on_click(move |_: &ClickEvent, window, _| {
            on_toggle(index);
            window.refresh();
        });
    v_flex().w_full()
            .min_w_0()
            .gap_1()
            .child(h_flex().gap_1()
                           .child(toggle)
                           .when(expanded, |line| line.child(copy_button(text, index))))
            .when(expanded, |column| {
                let body = match &markdown {
                    Some(state) => crate::markdown_view::markdown_view_for(
                        state,
                        style.ui_font_family.clone(),
                        &style.markdown_style,
                    ),
                    None => crate::markdown_view::markdown_view(
                        ("panel-context-summary-markdown", index as u64),
                        crate::reply_markdown::own_line_code_spans(text).into_owned(),
                        style.ui_font_family.clone(),
                        &style.markdown_style,
                    ),
                };
                column.child(div().w_full()
                                  .min_w_0()
                                  .px_3()
                                  .py_2()
                                  .rounded_md()
                                  .border_1()
                                  .border_color(style.border_color)
                                  .bg(style.card_color)
                                  .text_sm()
                                  .debug_selector(move || {
                                      format!("panel-context-summary-text-{index}")
                                  })
                                  .child(body))
            })
}

/// Copies the whole summary, as written, and says so - as a prompt's copy
/// control does. Shown only while the summary is open: collapsed, the row is
/// a single line that does not say what it would copy.
fn copy_button(text: &str, index: usize) -> Button {
    let text = text.to_owned();
    Button::new(("panel-copy-summary", index as u64))
        .icon(IconName::Copy)
        .tooltip(knot_core::l10n::t("panel.context_summary.copy"))
        .ghost()
        .xsmall()
        .debug_selector(move || format!("panel-copy-summary-{index}"))
        .on_click(move |_: &ClickEvent, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            window.push_notification(Notification::info(knot_core::l10n::t(
                                         "panel.context_summary.copied",
                                     )),
                                     cx);
        })
}
