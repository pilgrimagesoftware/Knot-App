//! Recall Prompt in a real workspace window (#561; `acp-panel-ui`,
//! "Recalling a prompt", and `queued-message-management`, "Recalling a
//! queued prompt").
//!
//! As in the collapse tests, the agent's type has no terminal process and no
//! ACP adapter, so nothing launches; the running turn is written straight
//! into the connected fake session's state.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::Entity;
use gpui_kit::Modifiers;
use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;
use parking_lot::Mutex;
use tempfile::TempDir;
use uuid::Uuid;

use crate::panel_session::PanelSessionSlot;
use crate::panel_state::{PanelMessage, PanelState, PromptDraft};
use crate::window_registry::{WindowKey, WindowRegistry};
use crate::workspace_window::WorkspaceWindow;
use crate::workspace_window::panel::prompt::PanelInputState;
use crate::workspace_window::prompt_queue::{PromptOrigin, QueuedPanelPrompt};

const INERT_AGENT_TYPE: &str = "recall-test-inert";

struct Fixture {
    window:    VisualTestContext,
    view:      Entity<WorkspaceWindow>,
    composer:  Entity<PanelInputState>,
    agent:     Uuid,
    state:     Arc<Mutex<PanelState>>,
    _settings: TempDir,
    _folder:   TempDir,
    _runtime:  tokio::runtime::Runtime,
}

/// A workspace window over one idle agent, with its composer focused and
/// the fixed keys bound.
fn window(cx: &mut TestAppContext) -> Fixture {
    let runtime = tokio::runtime::Runtime::new().expect("a tokio runtime");
    let slot = crate::workspace_window::panel::input::tests::ready_slot(&runtime);
    let state = match &*slot.lock() {
        PanelSessionSlot::Ready(handle) => handle.state(),
        _ => panic!("a ready session"),
    };
    let folder = TempDir::new().expect("a temporary agent folder");
    let mut store = knot_agents::AgentStore::new();
    let space = crate::tests::workspace("Only");
    let workspace_id = space.id;
    store.add_workspace(space);
    let agent = store.create(folder.path().to_string_lossy().into_owned(),
                             knot_agents::CreateOptions { agent_type:
                                                              Some(INERT_AGENT_TYPE.into()),
                                                          workspace_id: Some(workspace_id),
                                                          ..Default::default() });
    let store = Arc::new(Mutex::new(store));
    let messages = Arc::new(Mutex::new(knot_messaging::MessageStore::new()));
    let settings_dir = TempDir::new().expect("a temporary settings root");
    let settings = knot_core::Settings::with_store_root(settings_dir.path());
    let view = cx.update(|cx| {
                     gpui_kit::init(cx);
                     cx.bind_keys(crate::keymap::fixed_bindings().into_iter()
                                                                 .map(|fixed| fixed.binding));
                     WindowRegistry::install(cx);
                     crate::settings_global::install(settings, cx);
                     WorkspaceWindow::open(store,
                                           messages,
                                           workspace_id,
                                           crate::workspace_window::OpenRoute::Manager,
                                           cx);
                     WindowRegistry::workspace_view(WindowKey::Workspace(workspace_id), cx)
                         .expect("opening a workspace registers its view")
                 });
    let handle = cx.update(|cx| *cx.windows().first().expect("the workspace window"));
    let mut window = VisualTestContext::from_window(handle, cx);
    let composer = view.update_in(&mut window, |view, window, cx| {
                           view.panel_sessions.insert(agent, slot);
                           view.store.lock().set_activated(agent, true);
                           view.selected_agent = Some(agent);
                           cx.notify();
                           view.panel_prompt_input(agent, window, cx)
                       });
    window.run_until_parked();
    composer.update_in(&mut window, |state, window, cx| state.focus(window, cx));
    window.run_until_parked();
    Fixture { window,
              view,
              composer,
              agent,
              state,
              _settings: settings_dir,
              _folder: folder,
              _runtime: runtime }
}

impl Fixture {
    /// Changes the conversation's state, then draws the window again.
    fn edit(&mut self, change: impl FnOnce(&mut PanelState)) {
        change(&mut self.state.lock());
        self.view.update(&mut self.window, |_, cx| cx.notify());
        self.window.run_until_parked();
    }

    fn type_draft(&mut self, text: &str) {
        self.composer
            .update_in(&mut self.window, |state, window, cx| {
                state.set_value(text, window, cx);
            });
        self.window.run_until_parked();
    }

    /// The composer's text, and whether the caret sits at its end.
    fn composer(&mut self) -> (String, bool) {
        self.composer.update(&mut self.window, |state, _| {
                         let text = state.value().to_string();
                         let at_end = state.selected_range() == (text.len()..text.len());
                         (text, at_end)
                     })
    }

    fn stopping(&mut self) -> bool {
        let agent = self.agent;
        self.view.update(&mut self.window, |view, _| {
                     view.panel_stopping.contains(&agent)
                 })
    }

    fn recall_available(&mut self) -> bool {
        self.window.update(|window, cx| {
                       window.is_action_available(&crate::app_bootstrap::RecallPrompt, cx)
                   })
    }
}

/// The issue's case: a prompt sent with a typo, its turn running and part
/// way through an answer, and a new draft already started in the composer.
#[gpui_kit::test]
fn recalling_the_running_prompt_stops_the_turn_and_puts_it_back(cx: &mut TestAppContext) {
    let mut fixture = window(cx);
    let notes = PathBuf::from("/repo/notes.md");
    let draft = PromptDraft { text:        "fix teh bug in @notes.md".into(),
                              attachments: vec![notes.clone()], };
    fixture.edit(|state| {
        state.push_recallable_prompt("fix teh bug in @notes.md\n\nAttached: /repo/notes.md".into(),
                                     true,
                                     draft);
        state.messages
             .push(PanelMessage::Assistant("Looking at the".into()));
    });
    fixture.type_draft("and run the tests");
    assert!(fixture.recall_available());
    assert!(!fixture.stopping());

    let control = fixture.window
                         .debug_bounds("panel-recall-prompt-0")
                         .expect("the running prompt has a recall control");
    // Revealed by pointing at the prompt, like its other controls.
    fixture.window
           .simulate_mouse_move(control.center(), None, Modifiers::none());
    fixture.window.run_until_parked();
    fixture.window
           .simulate_click(control.center(), Modifiers::none());
    fixture.window.run_until_parked();

    assert!(fixture.stopping(),
            "the turn is stopped the way Stop stops it");
    assert_eq!(fixture.composer(),
               ("fix teh bug in @notes.md\n\nand run the tests".to_owned(), true),
               "the prompt as written, then the draft, with the caret at the end");
    let agent = fixture.agent;
    let attached = fixture.view.update(&mut fixture.window, |view, _| {
                                   view.panel_pending_context.get(&agent).cloned()
                               });
    assert_eq!(attached,
               Some(vec![notes]),
               "its attachment comes back as a chip");
    let state = fixture.state.lock();
    assert_eq!(state.messages.len(),
               2,
               "the prompt and the partial answer stay");
    assert!(state.is_recalled(0));
    drop(state);
    assert!(fixture.window
                   .debug_bounds("panel-prompt-recalled-0")
                   .is_some(),
            "the prompt is marked recalled");
    assert!(fixture.window
                   .debug_bounds("panel-recall-prompt-0")
                   .is_none(),
            "and offers no second recall");
    assert!(!fixture.recall_available());
}

/// A queued prompt has not reached the agent: the key takes it back out of
/// the queue and stops nothing.
#[gpui_kit::test]
fn the_recall_key_takes_a_queued_prompt_back_without_stopping(cx: &mut TestAppContext) {
    let mut fixture = window(cx);
    // Busy with a turn Knot started, which cannot itself be recalled.
    fixture.edit(|state| state.push_prompt("check your inbox".into(), false));
    let agent = fixture.agent;
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.panel_prompt_queues.entry(agent).or_default().push(
                        QueuedPanelPrompt::new("second thoughts".into(), PromptOrigin::User)
                            .with_draft(Some(PromptDraft::text("second thoughts"))),
                    );
                    cx.notify();
                });
    fixture.window.run_until_parked();

    fixture.window
           .simulate_keystrokes(crate::consts::RECALL_PROMPT_CHORD);
    fixture.window.run_until_parked();

    assert_eq!(fixture.composer(), ("second thoughts".to_owned(), true));
    let queued = fixture.view.update(&mut fixture.window, |view, _| {
                                 view.panel_prompt_queues.get(&agent).map_or(0, Vec::len)
                             });
    assert_eq!(queued, 0, "it left the queue");
    assert!(!fixture.stopping(),
            "the running turn is not the user's to recall");
    assert!(!fixture.state.lock().is_recalled(0));
}

/// Once the turn is over there is nothing to recall - changing an earlier
/// prompt is #520's edit, not this.
#[gpui_kit::test]
fn a_finished_turn_offers_no_recall(cx: &mut TestAppContext) {
    let mut fixture = window(cx);
    fixture.edit(|state| {
               state.push_recallable_prompt("done".into(), true, PromptDraft::text("done"));
               state.turn_active = false;
           });
    assert!(!fixture.recall_available());
    assert!(fixture.window
                   .debug_bounds("panel-recall-prompt-0")
                   .is_none());

    fixture.window
           .simulate_keystrokes(crate::consts::RECALL_PROMPT_CHORD);
    fixture.window.run_until_parked();
    assert_eq!(fixture.composer().0, "");
    assert!(!fixture.state.lock().is_recalled(0));
}

/// Through the composer's own send: what comes back is what the user wrote,
/// not the prompt as sent with its `Attached:` line.
#[gpui_kit::test]
fn a_prompt_sent_from_the_composer_comes_back_as_written(cx: &mut TestAppContext) {
    let mut fixture = window(cx);
    let notes = PathBuf::from("/repo/notes.md");
    let agent = fixture.agent;
    fixture.type_draft("fix teh bug in @notes.md");
    fixture.view
           .update_in(&mut fixture.window, |view, window, cx| {
               view.panel_pending_context
                   .insert(agent, vec![notes.clone()]);
               view.send_panel_prompt(agent, window, cx);
           });
    fixture.window.run_until_parked();
    // The fake adapter never answers a prompt, so the turn is still running.
    assert_eq!(fixture.composer().0, "", "sent");
    assert!(fixture.state.lock().turn_active);

    fixture.window
           .simulate_keystrokes(crate::consts::RECALL_PROMPT_CHORD);
    fixture.window.run_until_parked();

    assert_eq!(fixture.composer(),
               ("fix teh bug in @notes.md".to_owned(), true));
    let attached = fixture.view.update(&mut fixture.window, |view, _| {
                                   view.panel_pending_context.get(&agent).cloned()
                               });
    assert_eq!(attached, Some(vec![notes]));
    assert!(fixture.stopping());
}

/// Windows delivers `AltGr` as Ctrl+Alt, and `AltGr`+Z is `ż` on Polish
/// layouts: typing it while a turn runs must not stop the turn (#568). Vacuous
/// on macOS, where Ctrl+Alt was never the chord; the Linux and Windows CI jobs
/// fail it with the old binding.
#[gpui_kit::test]
fn the_altgr_chord_does_not_recall_the_prompt(cx: &mut TestAppContext) {
    let mut fixture = window(cx);
    let agent = fixture.agent;
    fixture.type_draft("zażółć");
    fixture.view
           .update_in(&mut fixture.window, |view, window, cx| {
               view.send_panel_prompt(agent, window, cx);
           });
    fixture.window.run_until_parked();
    assert!(fixture.state.lock().turn_active);

    fixture.window.simulate_keystrokes("ctrl-alt-z");
    fixture.window.run_until_parked();

    assert!(!fixture.stopping(), "the turn keeps running");
    assert_eq!(fixture.composer().0, "", "nothing came back");

    // The prompt was recallable all along: the real chord takes it back.
    fixture.window
           .simulate_keystrokes(crate::consts::RECALL_PROMPT_CHORD);
    fixture.window.run_until_parked();
    assert_eq!(fixture.composer().0, "zażółć");
}

/// Prompts Knot sends of its own accord go through the same delivery as the
/// user's, and must not come back as the user's draft: an inbox nudge running
/// and an Autopilot reply queued behind it are neither of them recallable.
/// A prompt the user queues after them is, which shows the check is the
/// origin and not the state.
#[gpui_kit::test]
fn prompts_knot_sent_itself_cannot_be_recalled(cx: &mut TestAppContext) {
    let mut fixture = window(cx);
    let agent = fixture.agent;
    fixture.view.update(&mut fixture.window, |view, cx| {
                    assert!(view.deliver_panel_prompt(agent,
                                                      "check your inbox".into(),
                                                      PromptOrigin::InboxNudge));
                    assert!(view.deliver_panel_prompt(agent,
                                                      "carry on".into(),
                                                      PromptOrigin::Autopilot));
                    cx.notify();
                });
    fixture.window.run_until_parked();
    let (running, queued) =
        fixture.view.update(&mut fixture.window, |view, _| {
                        (view.panel_prompts_in_flight.contains_key(&agent)
                         || fixture_turn_active(view, agent),
                         view.panel_prompt_queues.get(&agent).map_or(0, Vec::len))
                    });
    assert!(running, "the nudge is the running turn");
    assert_eq!(queued, 1, "the Autopilot reply waits behind it");

    let recallable = fixture.view
                            .update(&mut fixture.window, |view, _| view.can_recall_prompt(agent));
    assert!(!recallable);
    assert!(!fixture.recall_available());
    fixture.window
           .simulate_keystrokes(crate::consts::RECALL_PROMPT_CHORD);
    fixture.window.run_until_parked();
    assert_eq!(fixture.composer().0, "", "nothing came back");
    assert!(!fixture.stopping(), "and nothing was stopped");
    let queued = fixture.view.update(&mut fixture.window, |view, _| {
                                 view.panel_prompt_queues.get(&agent).map_or(0, Vec::len)
                             });
    assert_eq!(queued, 1, "the Autopilot reply is still queued");

    // The same delivery with the user's origin is recallable.
    fixture.view.update(&mut fixture.window, |view, cx| {
                    assert!(view.deliver_panel_prompt(agent, "mine".into(), PromptOrigin::User));
                    cx.notify();
                });
    fixture.window.run_until_parked();
    assert!(fixture.recall_available());
}

fn fixture_turn_active(view: &WorkspaceWindow, agent: Uuid) -> bool {
    view.panel_sessions
        .get(&agent)
        .is_some_and(|slot| match &*slot.lock() {
            PanelSessionSlot::Ready(handle) => handle.state().lock().turn_active,
            _ => false,
        })
}
