//! The copy control a prompt, a reply and an opened context summary share:
//! an icon button that puts the text on the clipboard and says so.
//!
//! Size, visibility and the debug selector stay with the caller - a prompt's
//! is hidden until hover, a summary's is extra small - so this only owns
//! what the three must agree on: the icon, the ghost variant, and copying
//! followed by a notification.

use gpui_kit::ClickEvent;
use gpui_kit::ClipboardItem;
use gpui_kit::ElementId;
use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::notification::Notification;

/// What one copy control shows and copies.
pub(super) struct CopyControl {
    pub(super) id:          ElementId,
    /// l10n key for the tooltip.
    pub(super) tooltip_key: &'static str,
    /// l10n key for the notification raised once the text is copied.
    pub(super) copied_key:  &'static str,
    /// Copied as is: the message's source, not what was rendered from it.
    pub(super) text:        String,
}

/// Builds the control; the caller sizes and places it.
pub(super) fn copy_control(control: CopyControl) -> Button {
    let CopyControl { id,
                      tooltip_key,
                      copied_key,
                      text, } = control;
    Button::new(id).icon(IconName::Copy)
                   .tooltip(knot_core::l10n::t(tooltip_key))
                   .ghost()
                   .on_click(move |_: &ClickEvent, window, cx| {
                       cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                       window.push_notification(Notification::info(knot_core::l10n::t(copied_key)),
                                                cx);
                   })
}
