//! A link clicked in rendered Markdown goes through Knot's link policy
//! (`crate::link_policy`), drawn through Knot's own
//! [`crate::markdown_view`] so the view under test is the one replies, the
//! Markdown pane and the artifact panel use.
//!
//! A web link still opens: `link_tooltip`'s tests click one and see it
//! reach the platform. Which URLs count as web links is `link_policy`'s unit
//! tests.

use gpui_kit::AppContext;
use gpui_kit::Context;
use gpui_kit::Entity;
use gpui_kit::IntoElement;
use gpui_kit::Modifiers;
use gpui_kit::Render;
use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;
use gpui_kit::Window;
use gpui_kit::WindowOptions;
use gpui_kit::base::text::TextViewState;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Root;
use gpui_kit::point;
use gpui_kit::px;

use crate::markdown_view::{MarkdownStyle, markdown_view_for};
use crate::tests::support::Slot;
use crate::tests::support::opened;

struct LinkProbe {
    state: Entity<TextViewState>,
}

impl Render for LinkProbe {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        markdown_view_for(&self.state,
                          "Helvetica".into(),
                          &MarkdownStyle::new(cx.theme(), "Helvetica".into(), px(14.)))
    }
}

/// A `file:` link is not handed to the system. gpui-kit's own handling,
/// which this replaces, opens any scheme through `cx.open_url` - what the
/// test platform records. That it is refused with a notice rather than
/// dropped is `link_policy`'s `click_outcome`, tested there: the in-window
/// notification list is private to gpui-kit.
#[gpui_kit::test]
fn a_file_link_is_not_handed_to_the_system(cx: &mut TestAppContext) {
    let state = Slot::new();
    let state_slot = state.clone();
    let window = opened(cx.update(|cx| {
                       gpui_kit::init(cx);
                       cx.open_window(WindowOptions::default(), move |window, cx| {
                             let text = cx.new(|cx| {
                                              TextViewState::markdown("[full log](file:///tmp/knot-link-policy-test.command)",
                                                                      cx)
                                          });
                             state_slot.set(text.clone());
                             let view = cx.new(|_| LinkProbe { state: text });
                             cx.new(|cx| Root::new(view, window, cx))
                         })
                   }), cx);
    let state = state.take();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();

    // The link is the whole paragraph, so its first characters are on it.
    let bounds = state.read_with(&cx, |state, _| state.bounds());
    cx.simulate_click(bounds.origin + point(px(4.), px(4.)), Modifiers::none());
    cx.run_until_parked();

    assert_eq!(cx.opened_url(), None, "the link must not reach the system");
}
