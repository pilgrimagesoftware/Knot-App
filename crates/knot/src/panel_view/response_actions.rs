//! A finished response's action bar, and the in-flight response's
//! auto-scroll toggle that stands in its place while it streams.

use std::rc::Rc;

use gpui_kit::ClickEvent;
use gpui_kit::ClipboardItem;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ListOffset;
use gpui_kit::ListState;
use gpui_kit::ParentElement;
use gpui_kit::Styled;
use gpui_kit::assets::IconName;
use gpui_kit::base::h_flex;
use gpui_kit::component::Sizable;
use gpui_kit::component::WindowExt;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::notification::Notification;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::px;

use super::callbacks::PanelCallbacks;
use super::message::RESPONSE_HOVER_GROUP;

/// The in-flight response's auto-scroll toggle, per the track toggle
/// design's per-response scope - shown only on the currently streaming
/// response, replaced by the response action bar once it finalizes.
pub(super) fn render_track_toggle(tracking: bool, on_toggle: Rc<dyn Fn()>) -> impl IntoElement {
    h_flex().child(Button::new("panel-track-toggle").icon(if tracking {
                                                              IconName::CircleDot
                                                          }
                                                          else {
                                                              IconName::Circle
                                                          })
                                                    .tooltip(if tracking {
                                                                 "Following new output"
                                                             }
                                                             else {
                                                                 "Not following new output"
                                                             })
                                                    .ghost()
                                                    .small()
                                                    .on_click(move |_: &ClickEvent, _, _| {
                                                        on_toggle()
                                                    }))
}

/// What one response's action bar acts on.
pub(super) struct ResponseActions {
    /// The response's text, for copy and reply.
    pub(super) text:            String,
    /// The user message that prompted it, if any, for "scroll to user input".
    pub(super) user_index:      Option<usize>,
    /// The response's own index, which keys its buttons.
    pub(super) index:           usize,
    /// Whether the response is pinned (#526).
    pub(super) pinned:          bool,
    /// Whether the bar shows only while the response is hovered (#313).
    pub(super) reveal_on_hover: bool,
}

/// A finalized response's action bar: copy, reply, pin, scroll to the user
/// message that prompted it, and scroll to the top of the conversation.
///
/// On an earlier response the bar appears only while the response is
/// hovered, as a prompt's copy control does. It is `Visibility::Hidden`, not
/// absent, so its row is reserved and revealing it moves nothing; a hidden
/// element paints none of its children and registers none of their
/// listeners, so the hidden buttons cannot be clicked either.
///
/// The two scroll buttons drive the `ListState` directly (rather than a
/// `ScrollHandle`) so they also stop tail-following - `scroll_to` on an
/// earlier item does that on its own - and then call `on_manual_scroll` so
/// the caller clears its own tracking flag, keeping the reconciler from
/// pulling the view straight back to the tail. Button ids carry `index` so
/// each response's bar is a distinct hit target under virtualization.
pub(super) fn render_response_actions(actions: ResponseActions, list: &ListState,
                                      callbacks: &PanelCallbacks)
                                      -> impl IntoElement {
    let ResponseActions { text,
                          user_index,
                          index,
                          pinned,
                          reveal_on_hover, } = actions;
    let scroll_to_user = list.clone();
    let scroll_to_top = list.clone();
    let manual_to_user = callbacks.on_manual_scroll.clone();
    let manual_to_top = callbacks.on_manual_scroll.clone();
    let on_reply = callbacks.on_reply.clone();
    let reply_text = text.clone();
    h_flex()
        .id(("panel-response-actions", index as u64))
        .debug_selector(move || format!("panel-response-actions-{index}"))
        .gap_1()
        .when(reveal_on_hover, |bar| {
            bar.invisible()
               .group_hover(RESPONSE_HOVER_GROUP, |style| style.visible())
        })
        .child(
            Button::new(("panel-copy-response", index as u64))
                .icon(IconName::Copy)
                .tooltip(knot_core::l10n::t("panel.copy_response"))
                .ghost()
                .small()
                .on_click(move |_: &ClickEvent, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    window.push_notification(
                        Notification::info(knot_core::l10n::t("panel.copied_response")),
                        cx,
                    );
                }),
        )
        .child(
            Button::new(("panel-reply-response", index as u64))
                .icon(IconName::Reply)
                .tooltip(knot_core::l10n::t("panel.reply_to_response"))
                .ghost()
                .small()
                .on_click(move |_: &ClickEvent, window, cx| {
                    on_reply(reply_text.clone(), window, cx)
                }),
        )
        .child(super::pins::pin_button("panel-pin-response",
                                       index,
                                       pinned,
                                       callbacks.on_toggle_pin.clone()))
        .children(user_index.map(|user_index| {
            Button::new(("panel-scroll-to-user", index as u64))
                .icon(IconName::ArrowUp)
                .tooltip(knot_core::l10n::t("panel.scroll_to_your_message"))
                .ghost()
                .small()
                .on_click(move |_: &ClickEvent, _, _| {
                    scroll_to_user.scroll_to(ListOffset {
                        item_ix: user_index,
                        offset_in_item: px(0.),
                    });
                    manual_to_user();
                })
        }))
        .child(
            Button::new(("panel-scroll-to-top", index as u64))
                .icon(IconName::ChevronsUp)
                .tooltip(knot_core::l10n::t("panel.scroll_to_top"))
                .ghost()
                .small()
                .on_click(move |_: &ClickEvent, _, _| {
                    scroll_to_top.scroll_to(ListOffset {
                        item_ix: 0,
                        offset_in_item: px(0.),
                    });
                    manual_to_top();
                }),
        )
}
