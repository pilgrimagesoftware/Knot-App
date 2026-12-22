//! A compaction summary's entry (#610), drawn into a real window: collapsed
//! until opened, and opened by a click or from the keyboard.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::Keystroke;
use gpui_kit::ParentElement;
use gpui_kit::Styled;

use crate::panel_state::PanelMessage;
use crate::panel_state::PanelState;
use crate::panel_view::context_summary::ContextSummaryRow;
use crate::panel_view::context_summary::render_context_summary;
use crate::panel_view::context_summary::toggle_tooltip_key;
use crate::panel_view::message_tests::panel_style;

const TOGGLE: &str = "panel-context-summary-0";
const TEXT: &str = "panel-context-summary-text-0";

/// A view whose whole body is the summary at index 0 of a shared state, so
/// the test can read what the toggle changed.
struct SummaryView {
    state: Rc<RefCell<PanelState>>,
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
                                      }) };
        gpui_kit::div().size_full()
                       .child(render_context_summary(row, &panel_style()))
    }
}

fn summarized_state() -> PanelState {
    let mut state = PanelState::new();
    state.messages
         .push(PanelMessage::ContextSummary("1. Primary Request: fix the build".to_string()));
    state
}

fn open_window(cx: &mut gpui_kit::TestAppContext)
               -> (Rc<RefCell<PanelState>>, gpui_kit::VisualTestContext) {
    cx.update(gpui_kit::init);
    let state = Rc::new(RefCell::new(summarized_state()));
    let shared = Rc::clone(&state);
    let window = cx.add_window(move |_, _| SummaryView { state: shared });
    let cx = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    (state, cx)
}

fn redraw(cx: &mut gpui_kit::VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_summary_draws_collapsed_and_a_click_opens_it(cx: &mut gpui_kit::TestAppContext) {
    let (state, mut cx) = open_window(cx);

    let toggle = cx.debug_bounds(TOGGLE).expect("the toggle is drawn");
    assert!(cx.debug_bounds(TEXT).is_none(),
            "a summary starts collapsed");

    cx.simulate_click(toggle.center(), gpui_kit::Modifiers::default());
    redraw(&mut cx);

    assert!(state.borrow().is_context_summary_expanded(0));
    assert!(cx.debug_bounds(TEXT).is_some(),
            "an opened summary shows its text");
}

#[gpui_kit::test]
fn the_keyboard_reaches_and_toggles_a_summary(cx: &mut gpui_kit::TestAppContext) {
    let (state, mut cx) = open_window(cx);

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
