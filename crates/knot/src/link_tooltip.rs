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
use gpui_kit::Empty;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::Pixels;
use gpui_kit::Render;
use gpui_kit::SharedString;
use gpui_kit::Styled;
use gpui_kit::Window;
use gpui_kit::component::ActiveTheme;
use gpui_kit::div;
use gpui_kit::px;

use crate::consts::LINK_TOOLTIP_MAX_WIDTH;

struct LinkLabel {
    text:        SharedString,
    /// The height of the link's own line, which the label stays clear of.
    line_height: Pixels,
}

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
                         .child(self.text.clone());
        // gpui puts a tooltip's corner at the pointer, and flips it above the
        // pointer at the window's bottom edge: a line's height
        // on both sides clears the link wherever in its line the pointer is.
        div().py(self.line_height).child(label)
    }
}

/// The label for a link to `url`. gpui-kit calls this while it lays the link
/// out, so the window's line height is that of the link's text.
///
/// A footnote's link gets an empty one: it stays in the text, at an address
/// gpui-kit makes up.
pub(crate) fn link_label(url: &SharedString, window: &mut Window, cx: &mut App) -> AnyView {
    if url.starts_with("#fn-") || url.starts_with("#fnref-") {
        return cx.new(|_| Empty).into();
    }
    let text = tooltip_text(url);
    let line_height = window.line_height();
    cx.new(|_| LinkLabel { text, line_height }).into()
}

/// What the tooltip shows for `url`: the address with every character that
/// could hide or reorder part of it written out, so it reads as where the
/// link goes - the same escaping as the notice a refused link raises.
pub(crate) fn tooltip_text(url: &str) -> SharedString {
    knot_git::visible(url).into()
}

#[cfg(test)]
mod tests;
