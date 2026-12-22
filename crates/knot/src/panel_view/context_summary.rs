//! A compaction summary's entry (#610): one line naming what it is, which
//! opens to the summary below it.
//!
//! The control is a `Button`, not a clickable row as a tool call's header is,
//! so it is a tab stop and Enter or Space toggles it: a summary can run to
//! pages, and the keyboard has to be able to get past it or into it.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "A context summary is
//! collapsed".

use std::rc::Rc;

use gpui_kit::ClickEvent;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::Styled;
use gpui_kit::base::v_flex;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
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
                            on_toggle, } = row;
    v_flex().w_full()
            .min_w_0()
            .gap_1()
            .child(Button::new(("panel-context-summary", index as u64))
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
                       }))
            .when(expanded, |column| {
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
                                  .child(text.to_string()))
            })
}
