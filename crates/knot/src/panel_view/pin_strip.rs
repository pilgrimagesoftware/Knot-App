//! The pin strip (#526): the messages the user pinned in an agent's
//! conversation, listed above it, most recently pinned first. A row jumps to
//! its message; its control unpins it.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "Pinning messages".

use std::rc::Rc;

use gpui_kit::AnyElement;
use gpui_kit::ClickEvent;
use gpui_kit::Hsla;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::StatefulInteractiveElement;
use gpui_kit::Styled;
use gpui_kit::assets::IconName;
use gpui_kit::base::h_flex;
use gpui_kit::base::v_flex;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::div;
use gpui_kit::px;

use super::panel_list::PanelList;
use crate::consts::{PIN_STRIP_MAX_HEIGHT, PIN_STRIP_VISIBLE};
use crate::panel_state::{PinAuthor, PinnedMessage};
use crate::timestamp::relative_timestamp;

/// The theme colours the strip draws with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PinStripColors {
    pub(crate) muted:  Hsla,
    pub(crate) border: Hsla,
    pub(crate) hover:  Hsla,
}

/// What the strip is drawn from.
pub(crate) struct PinStrip {
    /// Keys the strip's elements, so two agents' panes in one window keep
    /// their own scroll position and hit targets.
    pub(crate) key:            u64,
    pub(crate) pins:           Vec<PinnedMessage>,
    /// The conversation's list, which a row scrolls, and the pane's pin
    /// state, which a row highlights through and the expand control flips.
    pub(crate) panel:          PanelList,
    pub(crate) on_unpin:       Rc<dyn Fn(usize)>,
    /// Stops the conversation following new output, as scrolling there by
    /// hand would: a jump that the tail pulled straight back would be lost.
    pub(crate) stop_following: Rc<dyn Fn()>,
    pub(crate) colors:         PinStripColors,
}

/// The strip, or `None` with nothing pinned.
pub(crate) fn render_pin_strip(strip: PinStrip) -> Option<AnyElement> {
    if strip.pins.is_empty() {
        return None;
    }
    let hidden = strip.pins.len().saturating_sub(PIN_STRIP_VISIBLE);
    let expanded = hidden > 0 && strip.panel.pins.is_expanded();
    let shown = if expanded {
        strip.pins.len()
    }
    else {
        PIN_STRIP_VISIBLE
    };
    let rows =
        v_flex().w_full().min_w_0().gap_0p5().children(strip.pins
                                                            .iter()
                                                            .take(shown)
                                                            .map(|pin| pin_row(pin, &strip)));
    let rows = if expanded {
        crate::capped_scroll::capped_scroll(("panel-pin-list", strip.key),
                                            px(PIN_STRIP_MAX_HEIGHT),
                                            rows).into_any_element()
    }
    else {
        rows.into_any_element()
    };
    let more = (hidden > 0).then(|| {
                               let label = if expanded {
                                   knot_core::l10n::t("panel.pins_fewer")
                               }
                               else {
                                   knot_core::l10n::t_count("panel.pins_more", hidden as u64, &[])
                               };
                               let state = strip.panel.pins.clone();
                               Button::new("panel-pin-more").label(label)
                                                     .ghost()
                                                     .xsmall()
                                                     .debug_selector(|| "panel-pin-more".into())
                                                     .on_click(move |_: &ClickEvent, window, _| {
                                                         state.toggle_expanded();
                                                         window.refresh();
                                                     })
                           });
    Some(v_flex().id(("panel-pin-strip", strip.key))
                 .debug_selector(|| "panel-pin-strip".into())
                 .w_full()
                 .min_w_0()
                 .flex_shrink_0()
                 .px_3()
                 .py_1()
                 .gap_0p5()
                 .border_b_1()
                 .border_color(strip.colors.border)
                 .child(rows)
                 .children(more)
                 .into_any_element())
}

/// One pinned message: its kind, its time and its first line, which jump to
/// it, then its unpin control.
fn pin_row(pin: &PinnedMessage, strip: &PinStrip) -> impl IntoElement {
    let index = pin.index;
    let colors = strip.colors;
    let panel = strip.panel.clone();
    let stop_following = strip.stop_following.clone();
    let on_unpin = strip.on_unpin.clone();
    let author = knot_core::l10n::t(match pin.author {
                                        PinAuthor::User => "panel.pin_author_prompt",
                                        PinAuthor::Agent => "panel.pin_author_response",
                                    });
    h_flex().w_full()
            .min_w_0()
            .gap_1()
            .items_center()
            .child(h_flex().id(("panel-pin-jump", index as u64))
                           .debug_selector(move || format!("panel-pin-jump-{index}"))
                           .flex_1()
                           .min_w_0()
                           .gap_2()
                           .px_1()
                           .items_center()
                           .rounded_sm()
                           .cursor_pointer()
                           .hover(move |style| style.bg(colors.hover))
                           .text_xs()
                           .child(div().flex_shrink_0().text_color(colors.muted).child(author))
                           .children(pin.sent_at.map(|at| {
                                                    div().flex_shrink_0()
                                                         .text_color(colors.muted)
                                                         .child(relative_timestamp(at))
                                                }))
                           .child(div().flex_1()
                                       .min_w_0()
                                       .overflow_hidden()
                                       .whitespace_nowrap()
                                       .text_ellipsis()
                                       .child(pin.preview.clone()))
                           .on_click(move |_: &ClickEvent, window, _| {
                               panel.pins.reveal(&panel.list, index);
                               stop_following();
                               window.refresh();
                           }))
            .child(Button::new(("panel-pin-unpin", index as u64)).icon(IconName::PinOff)
                                                                 .tooltip(knot_core::l10n::t("panel.unpin_message"))
                                                                 .ghost()
                                                                 .xsmall()
                                                                 .debug_selector(move || {
                                                                     format!("panel-pin-unpin-{index}")
                                                                 })
                                                                 .on_click(move |_: &ClickEvent,
                                                                                 window,
                                                                                 _| {
                                                                     on_unpin(index);
                                                                     window.refresh();
                                                                 }))
}
