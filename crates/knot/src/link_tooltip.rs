//! A link's URL near the pointer while it rests on the link (#326), in
//! every Markdown surface: a panel response, the Markdown pane, anywhere a
//! `TextView` draws a link.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "A link shows where it
//! goes".
//!
//! gpui-kit's `TextView::link_tooltip` finds the link under the pointer and
//! places the label; this supplies what it draws. Every Markdown surface
//! gets it from `markdown_view`'s one configuration.

use gpui_kit::AnyView;
use gpui_kit::App;
use gpui_kit::AppContext;
use gpui_kit::Context;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::Render;
use gpui_kit::SharedString;
use gpui_kit::Styled;
use gpui_kit::Window;
use gpui_kit::component::ActiveTheme;
use gpui_kit::div;
use gpui_kit::px;

use crate::consts::LINK_TOOLTIP_GAP;
use crate::consts::LINK_TOOLTIP_MAX_WIDTH;

struct LinkLabel(SharedString);

impl Render for LinkLabel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let label = div().debug_selector(|| "link-url-tooltip".into())
                         .max_w(px(LINK_TOOLTIP_MAX_WIDTH))
                         .px_2()
                         .py_1()
                         .rounded_md()
                         .border_1()
                         .border_color(theme.border)
                         .bg(theme.popover)
                         .text_color(theme.popover_foreground)
                         .text_xs()
                         .shadow_md()
                         .overflow_hidden()
                         .whitespace_nowrap()
                         .text_ellipsis()
                         .child(self.0.clone());
        // gpui puts a tooltip's corner at the pointer, and flips it above the
        // pointer at the window's bottom edge: the gap clears the link's line
        // on whichever side the label ends up.
        div().py(px(LINK_TOOLTIP_GAP)).child(label)
    }
}

/// The label for a link to `url`.
pub(crate) fn link_label(url: &SharedString, _window: &mut Window, cx: &mut App) -> AnyView {
    let text = tooltip_text(url);
    cx.new(|_| LinkLabel(text)).into()
}

/// What the tooltip shows for `url`: the address with every character that
/// could hide or reorder part of it written out, so it reads as where the
/// link goes - the same escaping as the notice a refused link raises.
pub(crate) fn tooltip_text(url: &str) -> SharedString {
    knot_git::visible(url).into()
}

#[cfg(test)]
mod tests;
