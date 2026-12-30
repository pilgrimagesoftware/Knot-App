//! A scheduled run in a real workspace window (#404): what counts as busy,
//! and that a run on a deactivated agent activates it and restarts it once,
//! in a new conversation.
//!
//! The agents use an inert agent type - not a shell, no ACP adapter - so no
//! session actually launches. That pins the window-side sequence (activated,
//! one restart, conversation cleared) but not the adapter spawn count or the
//! startup prompt itself, which need a live session; those are covered by
//! `start_scheduled_run` going through `restart_agents`, the path a manual
//! "Restart with New Conversation" takes.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use parking_lot::Mutex;
use tempfile::TempDir;
use uuid::Uuid;

use crate::window_registry::{WindowKey, WindowRegistry};
use crate::workspace_window::WorkspaceWindow;
use crate::workspace_window::prompt_queue::{PromptOrigin, QueuedPanelPrompt};

const INERT_AGENT_TYPE: &str = "scheduling-test-inert";

struct Fixture {
    window:   VisualTestContext,
    view:     Entity<WorkspaceWindow>,
    store:    Arc<Mutex<knot_agents::AgentStore>>,
    messages: Arc<Mutex<knot_messaging::MessageStore>>,
    agent:    Uuid,
    other:    Uuid,
    _dir:     TempDir,
}

fn fixture(cx: &mut TestAppContext) -> Fixture {
    let mut store = knot_agents::AgentStore::new();
    let space = crate::tests::workspace("Only");
    let workspace_id = space.id;
    store.add_workspace(space);
    let mut make = |name: &str| {
        let id = store.create(format!("~/{name}"),
                              knot_agents::CreateOptions { agent_type:
                                                               Some(INERT_AGENT_TYPE.into()),
                                                           workspace_id: Some(workspace_id),
                                                           ..Default::default() });
        let token = store.agent(id).expect("the agent exists").restart_token;
        assert!(store.set_acp_session_id_if_current(id, token, format!("acp-{name}")));
        id
    };
    let agent = make("scripted");
    let other = make("sender");
    let store = Arc::new(Mutex::new(store));
    let messages = Arc::new(Mutex::new(knot_messaging::MessageStore::new()));
    let dir = TempDir::new().expect("a temporary settings root");
    cx.update(|cx| {
          gpui_kit::init(cx);
          WindowRegistry::install(cx);
          crate::settings_global::install(knot_core::Settings::with_store_root(dir.path()), cx);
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
    Fixture { window: VisualTestContext::from_window(handle, cx),
              view,
              store,
              messages,
              agent,
              other,
              _dir: dir }
}

impl Fixture {
    fn blocker(&mut self) -> Option<knot_core::schedule::SkipReason> {
        let id = self.agent;
        self.view
            .read_with(&self.window, |view, _| view.scheduled_run_blocker(id))
    }
}

#[gpui_kit::test]
fn an_idle_agent_with_nothing_owed_is_not_busy(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    assert_eq!(fixture.blocker(), None);
}

#[gpui_kit::test]
fn a_queued_prompt_makes_it_busy(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    let id = fixture.agent;
    fixture.view.update(&mut fixture.window, |view, _| {
                    view.panel_prompt_queues
                        .entry(id)
                        .or_default()
                        .push(QueuedPanelPrompt::new("next".into(), PromptOrigin::User));
                });
    assert_eq!(fixture.blocker(),
               Some(knot_core::schedule::SkipReason::PromptQueued));
}

#[gpui_kit::test]
fn an_unanswered_brief_makes_it_busy_until_it_replies(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    let (agent, sender) = (fixture.agent, fixture.other);
    {
        let mut messages = fixture.messages.lock();
        messages.add(knot_messaging::Message::new(sender, agent, "please review #12"));
        messages.mark_read(agent);
    }
    assert_eq!(fixture.blocker(),
               Some(knot_core::schedule::SkipReason::OwesReply),
               "a read, unanswered brief is work in hand");

    fixture.messages
           .lock()
           .add(knot_messaging::Message::new(agent, sender, "done"));
    assert_eq!(fixture.blocker(), None, "a reply settles it");
}

/// #626: a scheduled run has no grace period, so a brief left owed by a reply
/// that came before the read would skip every later run.
#[gpui_kit::test]
fn a_reply_sent_before_reading_the_brief_leaves_it_free(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    let (agent, sender) = (fixture.agent, fixture.other);
    let reply_sent = SystemTime::now() - Duration::from_secs(1);
    {
        let mut messages = fixture.messages.lock();
        messages.add(knot_messaging::Message { timestamp: reply_sent - Duration::from_secs(300),
                                       ..knot_messaging::Message::new(sender,
                                                                      agent,
                                                                      "please review #12") });
        messages.add(knot_messaging::Message { timestamp: reply_sent,
                                               ..knot_messaging::Message::new(agent, sender,
                                                                              "done") });
        messages.mark_read(agent);
    }
    assert_eq!(fixture.blocker(), None);
}

#[gpui_kit::test]
fn a_scheduled_run_activates_a_stopped_agent_and_restarts_it_once(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    let id = fixture.agent;
    fixture.store.lock().set_activated(id, false);
    let token = fixture.store
                       .lock()
                       .agent(id)
                       .expect("exists")
                       .restart_token;

    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.start_scheduled_run(id, cx)
                });

    let store = fixture.store.lock();
    let agent = store.agent(id).expect("exists");
    assert!(agent.activated,
            "a stopped agent is started, not only reset");
    assert_ne!(agent.restart_token, token, "it was restarted");
    assert_eq!(agent.acp_session_id, None, "in a new conversation");
}

/// #553 review: where a scheduled run reads the session's last activity, in
/// a window over a connected fake session - its start before any turn, its
/// last turn's end once one has ended, and nothing once the adapter has
/// ended or with no session at all.
#[gpui_kit::test]
fn the_last_activity_is_the_live_sessions_start_then_its_last_turn_end(cx: &mut TestAppContext) {
    use crate::panel_session::PanelSessionSlot;

    let mut fixture = fixture(cx);
    let id = fixture.agent;
    let last_active = |fixture: &mut Fixture| {
        fixture.view.read_with(&fixture.window, |view, _| {
                        view.scheduled_run_last_active(id)
                    })
    };
    assert_eq!(last_active(&mut fixture), None, "no session");

    let runtime = tokio::runtime::Runtime::new().expect("a tokio runtime");
    let slot = crate::workspace_window::panel::input::tests::ready_slot(&runtime);
    let (state, started) = match &*slot.lock() {
        PanelSessionSlot::Ready(handle) => (handle.state(), handle.started_at()),
        _ => unreachable!("ready_slot is ready"),
    };
    fixture.view.update(&mut fixture.window, |view, _| {
                    view.panel_sessions.insert(id, Arc::clone(&slot));
                });
    assert_eq!(last_active(&mut fixture),
               jiff::Timestamp::try_from(started).ok(),
               "before any turn: when the session started");

    state.lock().push_user_message("go".to_owned());
    assert_eq!(fixture.blocker(),
               Some(knot_core::schedule::SkipReason::TurnInProgress),
               "a turn in progress is what a run finds busy");
    std::thread::sleep(std::time::Duration::from_millis(5));
    state.lock()
         .apply(knot_acp::SessionEvent::Update(knot_acp::SessionUpdate::TurnEnd {
             stop_reason: knot_acp::StopReason::EndTurn,
         }));
    let ended = state.lock()
                     .turn_ended_at
                     .expect("the turn's end is recorded");
    assert!(ended > started);
    assert_eq!(last_active(&mut fixture),
               jiff::Timestamp::try_from(ended).ok(),
               "after a turn: when it ended");

    state.lock().ended = Some(knot_acp::SessionEndCause::ProcessExited { code: Some(1) });
    assert_eq!(last_active(&mut fixture),
               None,
               "an ended session is not live");
}
