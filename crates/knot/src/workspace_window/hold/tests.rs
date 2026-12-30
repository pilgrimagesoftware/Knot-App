//! Holding an agent in a real workspace window (#589, `agent-hold`).
//!
//! The session is a real handshake against a fake adapter that never answers
//! a prompt, so a turn runs until a test ends it. What a hold stops is here;
//! `autopilot` has its replies, `restart` the fresh-context restart and
//! `controls` what the user clicks and types, and `menus` the menu items.

use std::sync::Arc;

use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};
use knot_core::schedule::SkipReason;
use knot_messaging::Message;
use parking_lot::Mutex;
use tempfile::TempDir;
use uuid::Uuid;

use crate::panel_session::PanelSessionSlot;
use crate::panel_state::{PanelMessage, PanelState};
use crate::window_registry::{WindowKey, WindowRegistry};
use crate::workspace_window::WorkspaceWindow;
use crate::workspace_window::prompt_queue::PromptOrigin;

mod autopilot;
mod controls;
mod menus;
mod restart;

const INERT_AGENT_TYPE: &str = "hold-test-inert";

struct Fixture {
    window:   VisualTestContext,
    view:     Entity<WorkspaceWindow>,
    store:    Arc<Mutex<knot_agents::AgentStore>>,
    messages: Arc<Mutex<knot_messaging::MessageStore>>,
    state:    Arc<Mutex<PanelState>>,
    agent:    Uuid,
    sender:   Uuid,
    _dir:     TempDir,
    // Last: the session's tasks run on it.
    _runtime: tokio::runtime::Runtime,
}

/// A window showing an idle agent that has answered one prompt.
fn fixture(cx: &mut TestAppContext) -> Fixture {
    let runtime = tokio::runtime::Runtime::new().expect("a tokio runtime");
    let slot = crate::workspace_window::panel::input::tests::ready_slot(&runtime);
    let state = match &*slot.lock() {
        PanelSessionSlot::Ready(handle) => handle.state(),
        _ => unreachable!("ready_slot is ready"),
    };
    state.lock().messages = vec![PanelMessage::User("prompt".into()),
                                 PanelMessage::Assistant("response".into())];
    let mut store = knot_agents::AgentStore::new();
    let space = crate::tests::workspace("Only");
    let workspace_id = space.id;
    store.add_workspace(space);
    let mut make = |name: &str| {
        store.create(format!("~/{name}"),
                     knot_agents::CreateOptions { agent_type: Some(INERT_AGENT_TYPE.into()),
                                                  workspace_id: Some(workspace_id),
                                                  ..Default::default() })
    };
    let (agent, sender) = (make("reader"), make("sender"));
    let store = Arc::new(Mutex::new(store));
    let messages = Arc::new(Mutex::new(knot_messaging::MessageStore::new()));
    let dir = TempDir::new().expect("a temporary settings root");
    cx.update(|cx| {
          gpui_kit::init(cx);
          WindowRegistry::install(cx);
          let mut settings = knot_core::Settings::with_store_root(dir.path());
          settings.mcp_server_enabled = true;
          crate::settings_global::install(settings, cx);
          WorkspaceWindow::open(Arc::clone(&store),
                                Arc::clone(&messages),
                                workspace_id,
                                crate::workspace_window::OpenRoute::Manager,
                                cx);
      });
    cx.run_until_parked();
    let view = cx.update(|cx| {
                     WindowRegistry::workspace_view(WindowKey::Workspace(workspace_id), cx)
                         .expect("opening a workspace registers its view")
                 });
    let handle = cx.update(|cx| *cx.windows().first().expect("the workspace window"));
    let mut window = VisualTestContext::from_window(handle, cx);
    view.update(&mut window, |view, cx| {
            view.panel_sessions.insert(agent, slot);
            view.store.lock().set_activated(agent, true);
            view.selected_agent = Some(agent);
            cx.notify();
        });
    window.run_until_parked();
    Fixture { window,
              view,
              store,
              messages,
              state,
              agent,
              sender,
              _dir: dir,
              _runtime: runtime }
}

impl Fixture {
    fn update<R>(&mut self,
                 change: impl FnOnce(&mut WorkspaceWindow,
                        &mut gpui_kit::Context<WorkspaceWindow>)
                        -> R)
                 -> R {
        let result = self.view.update(&mut self.window, |view, cx| {
                                  let result = change(view, cx);
                                  cx.notify();
                                  result
                              });
        self.window.run_until_parked();
        result
    }

    fn hold(&mut self) {
        let agent = self.agent;
        self.update(|view, _| view.hold_agent(agent));
    }

    fn release(&mut self) {
        let agent = self.agent;
        self.update(|view, _| view.release_agent(agent));
    }

    fn held(&self) -> bool {
        self.store.lock().agent(self.agent).expect("exists").held
    }

    fn receive(&mut self, text: &str) {
        self.messages
            .lock()
            .add(Message::new(self.sender, self.agent, text));
    }

    /// One poll tick's nudging.
    fn nudge(&mut self) {
        self.update(|view, cx| view.deliver_inbox_nudges(cx));
    }

    fn send(&mut self, text: &str, origin: PromptOrigin) {
        let agent = self.agent;
        self.update(|view, _| assert!(view.deliver_panel_prompt(agent, text.into(), origin)));
    }

    /// Ends the running turn and hands over the next queued prompt.
    fn end_turn(&mut self) -> bool {
        let agent = self.agent;
        self.state.lock().turn_active = false;
        self.update(|view, _| {
                view.panel_prompts_in_flight.remove(&agent);
                view.drain_panel_prompt(agent)
            })
    }

    fn queued(&mut self) -> Vec<PromptOrigin> {
        let agent = self.agent;
        self.update(|view, _| {
                view.panel_prompt_queues
                    .get(&agent)
                    .into_iter()
                    .flatten()
                    .map(|prompt| prompt.origin)
                    .collect()
            })
    }

    /// The prompts handed to the agent since the fixture's own.
    fn delivered(&self) -> Vec<String> {
        self.state
            .lock()
            .messages
            .iter()
            .skip(2)
            .filter_map(|message| match message {
                PanelMessage::User(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn restart_for_fresh_context(&mut self) -> bool {
        self.update(WorkspaceWindow::restart_for_fresh_context)
    }

    fn shown(&mut self, selector: &'static str) -> bool {
        self.window.debug_bounds(selector).is_some()
    }

    fn click(&mut self, selector: &'static str) {
        let at = self.window
                     .debug_bounds(selector)
                     .unwrap_or_else(|| panic!("{selector} is drawn"))
                     .center();
        self.window.simulate_click(at, Modifiers::none());
        self.window.run_until_parked();
    }

    /// Presses `key` on each tab stop back from the composer, nearest first,
    /// until the agent is `held` or not as asked. The strip is the nearest
    /// and the latest response's bar next, so a few stops are enough.
    fn press_back_from_composer(&mut self, key: &'static str, held: bool) -> bool {
        (1..=6).any(|stops| {
                   self.focus_before_composer(stops);
                   self.press(key);
                   self.held() == held
               })
    }

    /// Focuses the composer, then moves back `stops` tab stops from it.
    fn focus_before_composer(&mut self, stops: usize) {
        let agent = self.agent;
        self.view.update_in(&mut self.window, |view, window, cx| {
                     let input = view.panel_prompt_input(agent, window, cx);
                     input.update(cx, |state, cx| state.focus(window, cx));
                     for _ in 0..stops {
                         window.focus_prev(cx);
                     }
                 });
        self.window.run_until_parked();
    }

    fn press(&mut self, key: &'static str) {
        self.window.simulate_keystrokes(key);
        self.window.simulate_event(gpui_kit::KeyUpEvent {
            keystroke: gpui_kit::Keystroke::parse(key).expect("a key"),
        });
        self.window.run_until_parked();
    }

    fn composer_focused(&mut self) -> bool {
        let agent = self.agent;
        self.view.update_in(&mut self.window, |view, window, cx| {
                     let input = view.panel_prompt_input(agent, window, cx);
                     gpui_kit::Focusable::focus_handle(input.read(cx), cx).is_focused(window)
                 })
    }
}

fn inbox_prompt() -> String {
    crate::app_support::CHECK_INBOX_PROMPT.to_owned()
}

/// "A message arrives during a hold", then "Release".
#[gpui_kit::test]
fn a_held_agent_is_not_nudged_until_released_and_then_once(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.hold();
    for text in ["one", "two", "three"] {
        fixture.receive(text);
        fixture.nudge();
    }
    assert_eq!(fixture.delivered(), [""; 0]);
    assert_eq!(fixture.queued(), []);
    assert_eq!(fixture.messages.lock().unread_count(fixture.agent), 3);

    fixture.release();
    fixture.nudge();
    fixture.nudge();

    assert_eq!(fixture.delivered(), [inbox_prompt()]);
    assert_eq!(fixture.queued(), []);
}

/// "A nudge was already queued": withdrawn by the hold, and sent once after
/// the release although the poll had recorded it as sent.
#[gpui_kit::test]
fn a_queued_nudge_is_withdrawn_and_sent_after_release(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.state.lock().turn_active = true;
    fixture.receive("while it works");
    fixture.nudge();
    assert_eq!(fixture.queued(), [PromptOrigin::InboxNudge]);

    fixture.hold();
    assert_eq!(fixture.queued(), []);
    assert!(!fixture.end_turn(), "nothing is left to send");

    fixture.release();
    fixture.nudge();
    assert_eq!(fixture.delivered(), [inbox_prompt()]);
}

/// The hold kept the message from the turn its nudge started, so the release
/// owes another nudge (#589 review).
#[gpui_kit::test]
fn a_message_withheld_from_its_own_turn_is_nudged_again(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.receive("one");
    fixture.nudge();
    fixture.hold();
    fixture.release();
    fixture.end_turn();
    fixture.nudge();
    fixture.nudge();
    assert_eq!(fixture.delivered(), [inbox_prompt(), inbox_prompt()]);
}

/// One the agent read before the hold is not.
#[gpui_kit::test]
fn a_message_read_before_the_hold_is_not_nudged_again(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.receive("one");
    fixture.nudge();
    fixture.messages.lock().mark_read(fixture.agent);
    fixture.hold();
    fixture.release();
    fixture.end_turn();
    fixture.nudge();
    assert_eq!(fixture.delivered(), [inbox_prompt()]);
}

/// "Answering an idle agent".
#[gpui_kit::test]
fn the_users_prompt_releases_an_idle_agent_and_goes_first(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.hold();
    fixture.receive("waiting");

    fixture.send("my answer", PromptOrigin::User);
    assert!(!fixture.held());
    fixture.nudge();
    assert_eq!(fixture.queued(), [PromptOrigin::InboxNudge]);

    assert!(fixture.end_turn());
    assert_eq!(fixture.delivered(),
               ["my answer".to_owned(), inbox_prompt()]);
}

/// "Answering during a turn", with a nudge already queued ahead of it.
#[gpui_kit::test]
fn a_queued_answer_keeps_the_hold_until_it_is_delivered(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.state.lock().turn_active = true;
    fixture.receive("waiting");
    fixture.nudge();
    fixture.hold();

    fixture.send("my answer", PromptOrigin::User);
    assert!(fixture.held(), "the running turn must not read its inbox");
    fixture.nudge();
    assert_eq!(fixture.queued(), [PromptOrigin::User]);

    assert!(fixture.end_turn());
    assert!(!fixture.held());
    fixture.nudge();
    assert!(fixture.end_turn());
    assert_eq!(fixture.delivered(),
               ["my answer".to_owned(), inbox_prompt()]);
}

/// "The queued answer is deleted".
#[gpui_kit::test]
fn deleting_the_queued_answer_leaves_it_held(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    let agent = fixture.agent;
    fixture.state.lock().turn_active = true;
    fixture.hold();
    fixture.send("my answer", PromptOrigin::User);

    fixture.update(|view, _| view.panel_prompt_queues.get_mut(&agent).unwrap().clear());
    assert!(!fixture.end_turn());

    assert!(fixture.held());
}

/// A broadcast is the user's prompt to each agent it reaches.
#[gpui_kit::test]
fn a_broadcast_ends_the_hold(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.hold();
    fixture.update(|view, _| view.broadcast_to_agents("everyone, stop"));
    assert!(!fixture.held());
    assert_eq!(fixture.delivered(), ["everyone, stop"]);
}

/// Only the user's prompts end a hold.
#[gpui_kit::test]
fn a_prompt_knot_sends_leaves_it_held(cx: &mut TestAppContext) {
    for origin in [PromptOrigin::InboxNudge,
                   PromptOrigin::Startup,
                   PromptOrigin::Autopilot]
    {
        let mut fixture = fixture(cx);
        fixture.hold();
        fixture.send("by itself", origin);
        assert!(fixture.held(), "{origin:?}");
        fixture.window.update(|window, _| window.remove_window());
        fixture.window.run_until_parked();
    }
}

/// The scheduled start and the idle policy both ask this.
#[gpui_kit::test]
fn a_held_agent_is_busy_to_the_schedule(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    let agent = fixture.agent;
    assert_eq!(fixture.update(|view, _| view.scheduled_run_blocker(agent)),
               None);
    fixture.hold();
    assert_eq!(fixture.update(|view, _| view.scheduled_run_blocker(agent)),
               Some(SkipReason::Held));
}
