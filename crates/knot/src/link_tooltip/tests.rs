//! A link's URL near the pointer (#326), through the real path: a
//! Markdown `TextView` in a window whose `Root` carries the plugin, the
//! pointer moved onto the link and away again.

use gpui_kit::AppContext;
use gpui_kit::Context;
use gpui_kit::IntoElement;
use gpui_kit::Modifiers;
use gpui_kit::MouseButton;
use gpui_kit::ParentElement;
use gpui_kit::Render;
use gpui_kit::ScrollEvent;
use gpui_kit::Styled;
use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;
use gpui_kit::Window;
use gpui_kit::WindowOptions;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Root;
use gpui_kit::div;
use gpui_kit::point;
use gpui_kit::px;

use crate::tests::support::Slot;
use crate::tests::support::opened;

/// One Markdown paragraph that opens with a link, the way a response draws
/// one.
///
/// Or nothing, once `shown` is cleared - as when the agent is switched.
struct LinkProbe {
    shown:     bool,
    /// Draws the paragraph at the bottom of the window, not the top.
    at_bottom: bool,
    font_size: f32,
    opening:   Opening,
}

/// What the paragraph starts with.
#[derive(Debug, Clone, Copy)]
enum Opening {
    Link,
    /// A link, the paragraph being a heading.
    HeadingLink,
    /// A footnote reference.
    Footnote,
}

impl Opening {
    fn markdown(self) -> &'static str {
        match self {
            Self::Link => "[the docs](https://example.com/docs) and then some plain words",
            Self::HeadingLink => "# [the docs](https://example.com/docs) and then some plain words",
            Self::Footnote => "[^note] and then some plain words\n\n[^note]: The note.",
        }
    }
}

impl Render for LinkProbe {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let column = div().size_full()
                          .flex()
                          .flex_col()
                          .w(px(800.))
                          .text_size(px(self.font_size));
        let column = if self.at_bottom {
            column.justify_end()
        }
        else {
            column
        };
        column.children(self.shown.then(|| {
                  crate::markdown_view::markdown_view(
                "link-probe",
                self.opening.markdown(),
                "Helvetica".into(),
                &crate::markdown_view::MarkdownStyle::new(
                    cx.theme(),
                    "Helvetica".into(),
                    px(self.font_size),
                ),
            )
              }))
    }
}

fn window(cx: &mut TestAppContext) -> VisualTestContext {
    window_and_probe(cx).0
}

fn window_and_probe(cx: &mut TestAppContext) -> (VisualTestContext, gpui_kit::Entity<LinkProbe>) {
    let probe = Slot::new();
    let probe_slot = probe.clone();
    let window = opened(cx.update(|cx| {
                              gpui_kit::init(cx);
                              cx.open_window(WindowOptions::default(), move |window, cx| {
                                    let view = cx.new(|_| LinkProbe { shown:     true,
                                                                      at_bottom: false,
                                                                      font_size: 14.,
                                                                      opening:   Opening::Link, });
                                    probe_slot.set(view.clone());
                                    cx.new(|cx| Root::new(view, window, cx))
                                })
                          }),
                        cx);
    let cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    (cx, probe.take())
}

fn point_at(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
    cx.run_until_parked();
    // A new hover asks for the frame that shows its label, which the test
    // platform runs only when told to.
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

fn tooltip_shown(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("link-url-tooltip").is_some()
}

#[gpui_kit::test]
fn resting_on_a_link_shows_its_url_and_leaving_hides_it(cx: &mut TestAppContext) {
    let mut cx = window(cx);
    // The test pointer starts at the window's corner, which is on the link.
    point_at(&mut cx, 10., 300.);
    assert!(!tooltip_shown(&mut cx),
            "nothing is shown away from the link");

    point_at(&mut cx, 10., 10.);
    assert!(tooltip_shown(&mut cx), "the link's URL is shown");

    point_at(&mut cx, 10., 300.);
    assert!(!tooltip_shown(&mut cx), "leaving the link hides it");
}

/// Plain words beside a link show nothing: the label is for links only.
#[gpui_kit::test]
fn plain_text_shows_no_url(cx: &mut TestAppContext) {
    let mut cx = window(cx);
    point_at(&mut cx, 10., 10.);
    assert!(tooltip_shown(&mut cx));

    point_at(&mut cx, 250., 10.);
    assert!(!tooltip_shown(&mut cx));
}

/// A footnote's number links to its note through an address gpui-kit makes
/// up, which says nothing to a reader.
#[gpui_kit::test]
fn a_footnote_shows_no_address(cx: &mut TestAppContext) {
    let (mut cx, probe) = window_and_probe(cx);
    probe.update(&mut cx, |probe, cx| {
             probe.opening = Opening::Footnote;
             cx.notify();
         });
    cx.run_until_parked();

    point_at(&mut cx, 10., 300.);
    point_at(&mut cx, 2., 8.);

    assert!(!tooltip_shown(&mut cx));
}

/// The label does not take the click, so the link under it stays clickable.
#[gpui_kit::test]
fn the_link_stays_clickable_under_its_label(cx: &mut TestAppContext) {
    let mut cx = window(cx);
    point_at(&mut cx, 10., 10.);
    assert!(tooltip_shown(&mut cx));

    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

/// A hand moves a little between press and release. That is still a click,
/// not the start of a text selection (#644).
#[gpui_kit::test]
fn a_click_that_moves_a_little_still_opens_the_link(cx: &mut TestAppContext) {
    let mut cx = window(cx);
    point_at(&mut cx, 20., 10.);
    let (press, release) = (point(px(20.), px(10.)), point(px(22.), px(11.)));

    cx.simulate_mouse_down(press, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(release, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(release, MouseButton::Left, Modifiers::none());

    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

/// A trackpad can report a scroll that scrolls nothing during a click.
#[gpui_kit::test]
fn an_empty_scroll_during_a_click_still_opens_the_link(cx: &mut TestAppContext) {
    let mut cx = window(cx);
    let (press, release) = (point(px(20.), px(10.)), point(px(22.), px(11.)));

    cx.simulate_mouse_down(press, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(release, MouseButton::Left, Modifiers::none());
    cx.simulate_event(ScrollEvent { position: release,
                                    ..Default::default() });
    cx.run_until_parked();
    cx.simulate_mouse_up(release, MouseButton::Left, Modifiers::none());

    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

/// Dragging across a link selects its text and does not open it.
#[gpui_kit::test]
fn dragging_across_a_link_does_not_open_it(cx: &mut TestAppContext) {
    let mut cx = window(cx);
    let (press, release) = (point(px(10.), px(10.)), point(px(40.), px(10.)));

    cx.simulate_mouse_down(press, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(release, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(release, MouseButton::Left, Modifiers::none());

    assert_eq!(cx.opened_url(), None);
}

/// The label stays clear of the line the pointer is on, below it or, at the
/// window's bottom edge, above it (#644). Every step hovers the same URL, so
/// a label kept from smaller text would show.
#[gpui_kit::test]
fn the_label_does_not_cover_the_link(cx: &mut TestAppContext) {
    let (mut cx, probe) = window_and_probe(cx);
    let height = f32::from(cx.update(|window, _| window.viewport_size().height));
    for (font_size, opening, at_bottom, line_height) in [(14., Opening::Link, false, 22.),
                                                         (24., Opening::Link, false, 38.),
                                                         (24., Opening::Link, true, 38.),
                                                         (24., Opening::HeadingLink, false, 58.)]
    {
        probe.update(&mut cx, |probe, cx| {
                 (probe.font_size, probe.opening, probe.at_bottom) =
                     (font_size, opening, at_bottom);
                 cx.notify();
             });
        // Off the link first, so the label is placed afresh.
        point_at(&mut cx, 390., height / 2.);
        // The edge of the line farthest from where the label goes.
        let y = if at_bottom { height - 2. } else { 2. };
        point_at(&mut cx, 10., y);
        let label = cx.debug_bounds("link-url-tooltip").expect("a label");
        let clear = if at_bottom {
            label.bottom() <= px(height - line_height)
        }
        else {
            label.top() >= px(line_height)
        };
        assert!(clear,
                "{font_size}px, {opening:?}, at bottom {at_bottom}: {label:?}");
    }
}

/// The text under a still pointer goes away - the agent switched by
/// keyboard, the row scrolled out of the list - and its URL goes with it,
/// rather than staying over whatever is drawn there now.
#[gpui_kit::test]
fn the_url_goes_when_its_link_is_no_longer_drawn(cx: &mut TestAppContext) {
    let (mut cx, probe) = window_and_probe(cx);
    point_at(&mut cx, 10., 10.);
    assert!(tooltip_shown(&mut cx));

    probe.update(&mut cx, |probe, cx| {
             probe.shown = false;
             cx.notify();
         });
    cx.run_until_parked();

    assert!(!tooltip_shown(&mut cx));
}

/// The tooltip shows where the link goes: a right-to-left override or a
/// zero-width space is written out, not obeyed or hidden.
#[test]
fn the_tooltip_writes_out_invisible_and_reordering_characters() {
    let shown = super::tooltip_text("https://exa\u{200b}mple.com/\u{202e}fdp.exe");

    assert!(!shown.contains('\u{202e}') && !shown.contains('\u{200b}'),
            "{shown}");
    assert!(shown.contains("\\u{202e}") && shown.contains("\\u{200b}"),
            "{shown}");
    assert_eq!(super::tooltip_text("https://example.com/a"),
               "https://example.com/a");
}
