//! The app-level ticker that starts agents on their schedules (#404).
//!
//! Contract: `openspec/changes/session-scheduling` - "An agent can be started
//! on a schedule", "A scheduled run never discards the agent's work" and
//! "Missed runs run at most once, and only when recent".
//!
//! Window-independent by necessity: sessions live in workspace windows, and a
//! run must come due with the window closed. Each tick reads every scheduled
//! agent from the shared store, asks `knot_core::schedule::decide` what to do,
//! records the run as handled *before* acting - so no crash or slow tick can
//! handle it twice, and a relaunch reads it back - and only then starts it,
//! through the owning window (`WorkspaceWindow::start_scheduled_run`), opened
//! without taking focus from another app.
//!
//! A session the user is working in is never restarted (#553): a turn in
//! progress skips the run, and so does a live session that started or
//! finished a turn shortly before it. Each such skip is noted in the
//! conversation ([`note`]).
//!
//! A tick that arrives more than `GRACE` after a run does not by itself mean
//! the run was missed: the timer can stall while Knot runs on an awake but
//! locked Mac. [`awake`] tells the two apart (#621).

mod awake;
mod note;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

pub(crate) use awake::Absence;
use awake::Wakefulness;
use gpui_kit::{App, Entity, Global};
use jiff::{Timestamp, ZonedDateTime};
use knot_core::schedule::{Clock, RunDecision, Schedule, SkipReason, decide};
use note::Note;
use parking_lot::Mutex;
use uuid::Uuid;

use crate::consts::SCHEDULE_TICK_INTERVAL;
use crate::window_registry::{WindowKey, WindowRegistry};
use crate::workspace_window::WorkspaceWindow;
use crate::workspace_window::scheduling::owes_a_reply;

/// How an agent's latest scheduled run went, for its sidebar line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScheduleOutcome {
    Started(Timestamp),
    Skipped(Timestamp, SkipReason),
    /// Missed, with why Knot did not see it come due.
    Missed(Timestamp, Absence),
}

/// The latest outcome per agent, since launch. Runtime only: what the sidebar
/// says about a missed run is worth an hour, not a relaunch.
#[derive(Default)]
pub(crate) struct ScheduleOutcomes(pub(crate) BTreeMap<Uuid, ScheduleOutcome>);

impl Global for ScheduleOutcomes {}

/// Starts the ticker. Called once, at launch.
pub(crate) fn install(store: Arc<Mutex<knot_agents::AgentStore>>,
                      messages: Arc<Mutex<knot_messaging::MessageStore>>, cx: &mut App) {
    cx.set_global(ScheduleOutcomes::default());
    let mut awake = Wakefulness::launched(Instant::now(), Timestamp::now());
    cx.spawn(async move |cx| {
          // For the app's lifetime, like the adapter update check.
          loop {
              cx.background_executor().timer(SCHEDULE_TICK_INTERVAL).await;
              let now = ZonedDateTime::now();
              awake.observe(Instant::now(), now.timestamp());
              let clock = awake.clock(now);
              cx.update(|cx| tick(&store, &messages, &clock, awake.absence(), cx));
          }
      })
      .detach();
}

/// One scheduled agent, snapshotted under one store lock.
struct Scheduled {
    workspace:    Uuid,
    agent:        Uuid,
    schedule:     Schedule,
    last_handled: Option<Timestamp>,
}

/// One pass over every scheduled agent, at `clock.now` (the clock is a
/// parameter so the tests can choose it). `absence` is why a run missed on
/// this tick was not seen.
pub(crate) fn tick(store: &Arc<Mutex<knot_agents::AgentStore>>,
                   messages: &Arc<Mutex<knot_messaging::MessageStore>>, clock: &Clock,
                   absence: Absence, cx: &mut App) {
    // Snapshotted first, in its own statement: a guard in a `for` loop's
    // iterator expression lives until the loop ends, and the body takes the
    // store lock again - a deadlock, since `parking_lot` locks are not
    // reentrant.
    let scheduled_agents = scheduled_agents(&store.lock());
    for scheduled in scheduled_agents {
        let (workspace, agent) = (scheduled.workspace, scheduled.agent);
        let activity = activity(store, messages, workspace, agent, cx);
        let decision = decide(&scheduled.schedule,
                              scheduled.last_handled,
                              clock,
                              activity.busy,
                              activity.last_active);
        let Some(handled) = decision.handled()
        else {
            continue;
        };
        record_handled(store, &scheduled, handled, cx);
        match &decision {
            RunDecision::Start { .. } => {
                record_outcome(agent, ScheduleOutcome::Started(handled), cx);
                start_run(store, messages, workspace, agent, cx);
            }
            RunDecision::Skip { reason, .. } => {
                eprintln!("scheduled start: agent {agent} run {handled} skipped: {reason:?}");
                record_outcome(agent, ScheduleOutcome::Skipped(handled, *reason), cx);
                if let Some(text) = Note::for_skip(*reason) {
                    note(agent, workspace, handled, &clock.now, text, cx);
                }
            }
            RunDecision::Missed { .. } => {
                record_outcome(agent, ScheduleOutcome::Missed(handled, absence), cx);
            }
            RunDecision::NotDue => continue,
        }
        // The sidebar's clock line changes with every handled run, started
        // or not; nothing else would repaint an idle window for it.
        WindowRegistry::refresh(WindowKey::Workspace(workspace), cx);
    }
}

/// What a scheduled run must not discard, and when the session last did
/// something.
struct Activity {
    busy:        Option<SkipReason>,
    last_active: Option<Timestamp>,
}

/// `agent`'s activity, from the window owning its session.
fn activity(store: &Arc<Mutex<knot_agents::AgentStore>>,
            messages: &Arc<Mutex<knot_messaging::MessageStore>>, workspace: Uuid, agent: Uuid,
            cx: &mut App)
            -> Activity {
    if let Some(view) = WindowRegistry::workspace_view(WindowKey::Workspace(workspace), cx) {
        let view = view.read(cx);
        return Activity { busy:        view.scheduled_run_blocker(agent),
                          last_active: view.scheduled_run_last_active(agent), };
    }
    // No window, no session: only the user's hold, which outlives the window,
    // or a message it owes a reply to can make it busy, and nothing has been
    // active.
    let store = store.lock();
    let busy = if store.agent(agent).is_some_and(|agent| agent.held) {
        Some(SkipReason::Held)
    }
    else {
        owes_a_reply(&store, &messages.lock(), agent).then_some(SkipReason::OwesReply)
    };
    Activity { busy,
               last_active: None }
}

fn record_outcome(agent: Uuid, outcome: ScheduleOutcome, cx: &mut App) {
    cx.global_mut::<ScheduleOutcomes>().0.insert(agent, outcome);
}

/// Starts `agent`'s run through its workspace window, opened without taking
/// focus from another app.
fn start_run(store: &Arc<Mutex<knot_agents::AgentStore>>,
             messages: &Arc<Mutex<knot_messaging::MessageStore>>, workspace: Uuid, agent: Uuid,
             cx: &mut App) {
    let menu_store = Arc::clone(store);
    let start = move |view: Entity<WorkspaceWindow>, cx: &mut App| {
        view.update(cx, |view, cx| view.start_scheduled_run(agent, cx));
        // A window opened without focus never becomes the active one, which
        // is what otherwise rebuilds the Window menu; without this nothing
        // showed that the workspace was open (#456).
        crate::menu_bar::refresh_menu_bar_workspaces(&menu_store, cx);
    };
    WorkspaceWindow::open_for_schedule(Arc::clone(store),
                                       Arc::clone(messages),
                                       workspace,
                                       start,
                                       cx);
}

/// Tells `agent`'s conversation what its run at `run` did instead of
/// starting, if its window has a live session for it.
fn note(agent: Uuid, workspace: Uuid, run: Timestamp, now: &ZonedDateTime, note: Note,
        cx: &mut App) {
    let key = WindowKey::Workspace(workspace);
    if let Some(view) = WindowRegistry::workspace_view(key, cx) {
        let text = note.text(run, now);
        view.read(cx).note_scheduled_run(agent, text);
        WindowRegistry::refresh(key, cx);
    }
}

/// Every agent with a runnable schedule and a startup prompt to run, with
/// the run it last handled. Shell agents have neither.
fn scheduled_agents(store: &knot_agents::AgentStore) -> Vec<Scheduled> {
    store.workspaces()
         .iter()
         .flat_map(|workspace| {
             workspace.agent_ids
                      .iter()
                      .map(move |id| (workspace.id, *id))
         })
         .filter_map(|(workspace, id)| {
             let agent = store.agent(id)?;
             let schedule = agent.schedule.clone().filter(Schedule::is_runnable)?;
             if agent.is_shell() || agent.startup_prompt.is_none() {
                 return None;
             }
             let last_handled = store.schedule_run_handled(workspace, id)
                                     .and_then(|seconds| Timestamp::from_second(seconds).ok());
             Some(Scheduled { workspace,
                              agent: id,
                              schedule,
                              last_handled })
         })
         .collect()
}

/// Records the run as handled in the store and persists the UI-state
/// document, before anything acts on it.
fn record_handled(store: &Arc<Mutex<knot_agents::AgentStore>>, scheduled: &Scheduled,
                  handled: Timestamp, cx: &App) {
    // Scoped so the store guard is released before the write.
    let installed = {
        let mut store = store.lock();
        store.record_schedule_run_handled(scheduled.workspace,
                                          scheduled.agent,
                                          handled.as_second());
        crate::settings_global::write(cx, |settings| {
            settings.workspace_ui = store.saved_workspace_ui();
        })
    };
    if let Err(error) = installed.persist_workspace_ui() {
        eprintln!("failed to persist a handled scheduled run: {error}");
    }
}

#[cfg(test)]
mod tests;
