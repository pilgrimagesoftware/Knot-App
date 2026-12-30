//! Enter in a real workspace window's composer: which chord sends, which one
//! types a newline, and who gets the key first.
//!
//! The agent's session has a turn running, so what is sent waits in the
//! queue, where a test can read it.

use std::sync::Arc;

use gpui_kit::Entity;
use gpui_kit::TestAppContext;
use knot_core::LayoutMode;
use parking_lot::Mutex;

use crate::panel_session::PanelSessionSlot;
use crate::panel_state::{PanelState, PendingInput};
use crate::workspace_window::layout_test_support::{self, Spec};
use crate::workspace_window::panel::prompt::PanelInputState;

const DRAFT: &str = "fix the bug";

struct Fixture {
    base:     layout_test_support::Fixture,
    composer: Entity<PanelInputState>,
    state:    Arc<Mutex<PanelState>>,
    // Last: the session's tasks run on it.
    _runtime: tokio::runtime::Runtime,
}

/// One mid-turn agent whose composer has the focus and holds [`DRAFT`].
fn composer(shift_sends: bool, cx: &mut TestAppContext) -> Fixture {
    let runtime = tokio::runtime::Runtime::new().expect("a tokio runtime");
    let slot = crate::workspace_window::panel::input::tests::ready_slot(&runtime);
    let state = match &*slot.lock() {
        PanelSessionSlot::Ready(handle) => handle.state(),
        _ => panic!("a ready session"),
    };
    state.lock().turn_active = true;
    let mut base = layout_test_support::open(&Spec { agents:     &["one"],
                                                     companions: &[],
                                                     mode:       LayoutMode::Single,
                                                     panes:      &["one"],
                                                     focus:      0, },
                                             cx);
    let agent = base.id("one");
    let composer = base.view.update_in(&mut base.window, |view, window, cx| {
                                view.panel_sessions.insert(agent, slot);
                                view.store.lock().set_activated(agent, true);
                                view.selected_agent = Some(agent);
                                cx.notify();
                                view.panel_prompt_input(agent, window, cx)
                            });
    let mut fixture = Fixture { base,
                                composer,
                                state,
                                _runtime: runtime };
    fixture.set_shift_sends(shift_sends);
    fixture.type_draft(DRAFT);
    fixture
}

impl Fixture {
    fn set_shift_sends(&mut self, shift_sends: bool) {
        self.base.window.update(|_, cx| {
                            crate::settings_global::write(cx, |settings| {
                                settings.agent_panel_shift_enter_sends = shift_sends;
                            });
                        });
        self.base.window.run_until_parked();
    }

    fn type_draft(&mut self, text: &str) {
        self.composer
            .update_in(&mut self.base.window, |state, window, cx| {
                state.set_value(text, window, cx);
                state.set_selected_range(text.len()..text.len(), cx);
                state.focus(window, cx);
            });
        self.base.window.run_until_parked();
    }

    /// Presses `keys`, then reports what is left in the composer and what was
    /// sent.
    fn press(&mut self, keys: &str) -> (String, Vec<String>) {
        self.base.window.simulate_keystrokes(keys);
        self.base.window.run_until_parked();
        let agent = self.base.id("one");
        let left = self.composer
                       .read_with(&self.base.window, |state, _| state.value().to_string());
        let sent = self.base.view.read_with(&self.base.window, |view, _| {
                                     view.panel_prompt_queues
                                         .get(&agent)
                                         .into_iter()
                                         .flatten()
                                         .map(|prompt| prompt.text.clone())
                                         .collect()
                                 });
        (left, sent)
    }
}

/// The draft went, exactly as written, and the composer is empty.
fn sent() -> (String, Vec<String>) {
    (String::new(), vec![DRAFT.to_owned()])
}

/// Nothing went, and the composer holds `text`.
fn kept(text: &str) -> (String, Vec<String>) {
    (text.to_owned(), Vec::new())
}

/// Enter sends and Shift+Enter is the newline. The chord that sends never
/// also types (#565). Cmd+Enter (Ctrl elsewhere) sends too.
#[gpui_kit::test]
fn enter_sends_by_default(cx: &mut TestAppContext) {
    let newline = format!("{DRAFT}\n");
    for (keys, expected) in [("enter", sent()),
                             ("shift-enter", kept(&newline)),
                             ("secondary-enter", sent())]
    {
        assert_eq!(composer(false, cx).press(keys), expected, "{keys}");
        close_windows(cx);
    }
}

/// With the setting on the two swap, and Cmd+Enter does nothing.
#[gpui_kit::test]
fn shift_enter_sends_when_set(cx: &mut TestAppContext) {
    let newline = format!("{DRAFT}\n");
    for (keys, expected) in [("enter", kept(&newline)),
                             ("shift-enter", sent()),
                             ("secondary-enter", kept(DRAFT))]
    {
        assert_eq!(composer(true, cx).press(keys), expected, "{keys}");
        close_windows(cx);
    }
}

/// The fixture looks its window up as the first one open.
fn close_windows(cx: &mut TestAppContext) {
    for window in cx.update(|cx| cx.windows()) {
        cx.update(|cx| window.update(cx, |_, window, _| window.remove_window()))
          .expect("an open window");
    }
    cx.run_until_parked();
}

/// A composer already on screen follows a later change of the setting (#429).
#[gpui_kit::test]
fn an_open_composer_follows_a_changed_setting(cx: &mut TestAppContext) {
    let mut fixture = composer(false, cx);

    fixture.set_shift_sends(true);

    assert_eq!(fixture.press("enter"), kept(&format!("{DRAFT}\n")));
    fixture.type_draft(DRAFT);
    assert_eq!(fixture.press("shift-enter"), sent());
}

/// While the agent waits on a permission, neither chord sends or types.
#[gpui_kit::test]
fn a_blocked_composer_ignores_enter(cx: &mut TestAppContext) {
    let mut fixture = composer(false, cx);
    fixture.state.lock().pending_input =
        Some(PendingInput::Permission(knot_acp::PermissionRequest { rpc_id:
                                                                        serde_json::json!(9),
                                                                    tool_call_id:
                                                                        "tc1".to_string(),
                                                                    tool_call_title: None,
                                                                    tool_kind:       None,
                                                                    raw_input:       None,
                                                                    options:         Vec::new(), }));
    fixture.base
           .view
           .update(&mut fixture.base.window, |_, cx| cx.notify());
    fixture.base.window.run_until_parked();

    for keys in ["enter", "shift-enter", "secondary-enter"] {
        assert_eq!(fixture.press(keys), kept(DRAFT), "{keys}");
    }
}

/// An open lookup takes the send key to insert its entry, whichever one sends.
#[gpui_kit::test]
fn an_open_lookup_takes_enter_first(cx: &mut TestAppContext) {
    for (shift_sends, keys) in [(false, "enter"), (true, "shift-enter")] {
        let mut fixture = composer(shift_sends, cx);
        fixture.base.window.update(|_, cx| {
                               crate::settings_global::write(cx, |settings| {
                                   settings.add_prompt("Zebra", "Explain the stripes.")
                                           .expect("the prompt is added");
                               });
                           });
        fixture.type_draft("/Zebra");

        assert_eq!(fixture.press(keys), kept("Explain the stripes."), "{keys}");
        close_windows(cx);
    }
}
