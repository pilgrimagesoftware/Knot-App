//! A compaction summary's entry (#610), drawn into a real window: collapsed
//! until opened, and opened by a click or from the keyboard; once open, its
//! text can be selected and copied (#663).

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::AppContext;
use gpui_kit::Entity;
use gpui_kit::Keystroke;
use gpui_kit::Modifiers;
use gpui_kit::MouseButton;
use gpui_kit::ParentElement;
use gpui_kit::Styled;
use gpui_kit::WindowOptions;
use gpui_kit::component::Root;
use gpui_kit::component::text::TextViewState;
use gpui_kit::point;
use gpui_kit::px;

use crate::panel_state::PanelMessage;
use crate::panel_state::PanelState;
use crate::panel_view::context_summary::ContextSummaryRow;
use crate::panel_view::context_summary::render_context_summary;
use crate::panel_view::context_summary::toggle_tooltip_key;
use crate::panel_view::message_tests::panel_style;
use crate::tests::support::Slot;
use crate::tests::support::opened;

const TOGGLE: &str = "panel-context-summary-0";
const TEXT: &str = "panel-context-summary-text-0";
const COPY: &str = "panel-copy-summary-0";
/// A paragraph, not the list a real summary opens with: a drag that starts
/// in a list's marker gutter selects nothing in gpui-kit, for a reply as much
/// as a summary, and this is about the summary being selectable at all.
const SUMMARY: &str = "Primary Request: fix the build.";

/// A view whose whole body is the summary at index 0 of a shared state, so
/// the test can read what the toggle changed. The opened summary is drawn
/// from `markdown`, as the pane's kept state draws it.
struct SummaryView {
    state:    Rc<RefCell<PanelState>>,
    markdown: Entity<TextViewState>,
}

impl gpui_kit::Render for SummaryView {
    fn render(&mut self, _: &mut gpui_kit::Window, _: &mut gpui_kit::Context<Self>)
              -> impl gpui_kit::IntoElement {
        let state = self.state.borrow();
        let Some(PanelMessage::ContextSummary(text)) = state.messages.first()
        else {
            panic!("the fixture holds one context summary");
        };
        let toggled = Rc::clone(&self.state);
        let row = ContextSummaryRow { text,
                                      index: 0,
                                      expanded: state.is_context_summary_expanded(0),
                                      on_toggle: Rc::new(move |index| {
                                          toggled.borrow_mut().toggle_context_summary(index);
                                      }),
                                      markdown: Some(self.markdown.clone()) };
        gpui_kit::div().size_full()
                       .child(render_context_summary(row, &panel_style()))
    }
}

fn summarized_state() -> PanelState {
    let mut state = PanelState::new();
    state.messages
         .push(PanelMessage::ContextSummary(SUMMARY.to_string()));
    state
}

struct Opened {
    state:    Rc<RefCell<PanelState>>,
    markdown: Entity<TextViewState>,
    cx:       gpui_kit::VisualTestContext,
}

/// The summary in a window under a `Root`, which a copy's notification
/// needs.
fn open_window(cx: &mut gpui_kit::TestAppContext) -> Opened {
    cx.update(gpui_kit::init);
    let state = Rc::new(RefCell::new(summarized_state()));
    let shared = Rc::clone(&state);
    let markdown = Slot::new();
    let markdown_slot = markdown.clone();
    let window = opened(cx.update(|cx| {
                              cx.open_window(WindowOptions::default(), move |window, cx| {
                                    let text = cx.new(|cx| TextViewState::markdown(SUMMARY, cx));
                                    markdown_slot.set(text.clone());
                                    let view = cx.new(|_| SummaryView { state:    shared,
                                                                        markdown: text, });
                                    cx.new(|cx| Root::new(view, window, cx))
                                })
                          }),
                        cx);
    let cx = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    Opened { state,
             markdown: markdown.take(),
             cx }
}

/// Opens the summary with a click on its line.
fn open_summary(opened: &mut Opened) {
    let toggle = opened.cx.debug_bounds(TOGGLE).expect("the toggle is drawn");
    opened.cx
          .simulate_click(toggle.center(), Modifiers::default());
    redraw(&mut opened.cx);
}

fn redraw(cx: &mut gpui_kit::VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_summary_draws_collapsed_and_a_click_opens_it(cx: &mut gpui_kit::TestAppContext) {
    let mut opened = open_window(cx);

    assert!(opened.cx.debug_bounds(TEXT).is_none(),
            "a summary starts collapsed");
    assert!(opened.cx.debug_bounds(COPY).is_none(),
            "and offers nothing to copy");

    open_summary(&mut opened);

    assert!(opened.state.borrow().is_context_summary_expanded(0));
    assert!(opened.cx.debug_bounds(TEXT).is_some(),
            "an opened summary shows its text");
}

/// The copy control beside an opened summary puts the whole summary on the
/// clipboard (#663).
#[gpui_kit::test]
fn the_copy_control_copies_the_summary(cx: &mut gpui_kit::TestAppContext) {
    let mut opened = open_window(cx);
    open_summary(&mut opened);

    let copy = opened.cx
                     .debug_bounds(COPY)
                     .expect("an opened summary offers its copy control");
    opened.cx
          .simulate_click(copy.center(), Modifiers::default());
    opened.cx.run_until_parked();

    let copied = opened.cx
                       .update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(SUMMARY));
}

/// An opened summary's text is selectable, as a reply's is (#663): a drag
/// across it selects it.
#[gpui_kit::test]
fn a_drag_selects_the_opened_summary(cx: &mut gpui_kit::TestAppContext) {
    let mut opened = open_window(cx);
    open_summary(&mut opened);

    let bounds = opened.markdown
                       .read_with(&opened.cx, |state, _| state.bounds());
    let start = bounds.origin + point(px(1.), px(1.));
    let end = bounds.bottom_right() - point(px(1.), px(1.));
    opened.cx
          .simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    opened.cx
          .simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    opened.cx
          .simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    opened.cx.run_until_parked();

    let selected = opened.markdown
                         .read_with(&opened.cx, |state, _| state.selected_text());
    assert!(selected.contains(SUMMARY),
            "the summary is selected: {selected:?}");
}

#[gpui_kit::test]
fn the_keyboard_reaches_and_toggles_a_summary(cx: &mut gpui_kit::TestAppContext) {
    let Opened { state, mut cx, .. } = open_window(cx);

    cx.update(gpui_kit::Window::focus_next);
    for key in ["enter", "space"] {
        let keystroke = Keystroke::parse(key).expect("a valid keystroke");
        cx.simulate_event(gpui_kit::KeyDownEvent { keystroke:              keystroke.clone(),
                                                   is_held:                false,
                                                   prefer_character_input: false, });
        cx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
        redraw(&mut cx);
        let opened = key == "enter";
        assert_eq!(state.borrow().is_context_summary_expanded(0),
                   opened,
                   "after {key}");
    }
}

#[test]
fn the_toggle_tooltip_keys_resolve() {
    for expanded in [false, true] {
        let key = toggle_tooltip_key(expanded);
        assert_ne!(knot_core::l10n::t(key),
                   key,
                   "{key} is missing from the catalog");
    }
}
