//! Scheduled runs waiting for a turn in progress to end (#553).
//!
//! Contract: `openspec/specs/session-scheduling` - "A scheduled run never
//! discards the agent's work".
//!
//! A run that finds the agent mid-turn is recorded as handled at once, like
//! any other decision, so no later tick decides it again; what remains is
//! held here until the turn ends, the cap passes, or a newer occurrence of
//! the same schedule replaces it. One entry per agent: a newer occurrence
//! replaces the waiting one, so an agent never starts twice for one wait.
//!
//! Runtime only, like [`super::ScheduleOutcomes`]: a relaunch drops what was
//! waiting. The run was already handled, so it is not started late.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use gpui_kit::{App, Global};
use jiff::{Timestamp, ZonedDateTime};
use knot_core::schedule::{DeferredDecision, resolve_deferred};
use parking_lot::Mutex;
use uuid::Uuid;

use super::{ScheduleOutcome, activity, note, record_outcome, start_run};

/// One run waiting for its agent's turn to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeferredRun {
    pub(crate) workspace: Uuid,
    pub(crate) run:       Timestamp,
}

/// The runs waiting, by agent.
#[derive(Default)]
pub(crate) struct DeferredRuns(pub(crate) BTreeMap<Uuid, DeferredRun>);

impl Global for DeferredRuns {}

/// Starts or gives up every waiting run whose agent the tick did not just
/// decide a newer run for.
pub(super) fn resolve(store: &Arc<Mutex<knot_agents::AgentStore>>,
                      messages: &Arc<Mutex<knot_messaging::MessageStore>>, now: &ZonedDateTime,
                      decided_now: &BTreeSet<Uuid>, cx: &mut App) {
    let waiting: Vec<(Uuid, DeferredRun)> = cx.global::<DeferredRuns>()
                                              .0
                                              .iter()
                                              .filter(|(agent, _)| !decided_now.contains(agent))
                                              .map(|(agent, deferred)| (*agent, *deferred))
                                              .collect();
    for (agent, deferred) in waiting {
        // Deleted, or its schedule taken away, while it waited: nothing is
        // due any more.
        let still_scheduled = store.lock()
                                   .agent(agent)
                                   .and_then(|agent| agent.schedule.as_ref())
                                   .is_some_and(knot_core::schedule::Schedule::is_runnable);
        if !still_scheduled {
            cx.global_mut::<DeferredRuns>().0.remove(&agent);
            continue;
        }
        let busy = activity(store, messages, deferred.workspace, agent, cx).busy;
        match resolve_deferred(deferred.run, now.timestamp(), busy) {
            DeferredDecision::Wait => {}
            DeferredDecision::Start => {
                cx.global_mut::<DeferredRuns>().0.remove(&agent);
                eprintln!("scheduled start: agent {agent} run {} starts now its turn has ended",
                          deferred.run);
                record_outcome(agent, ScheduleOutcome::Started(deferred.run), cx);
                start_run(store, messages, deferred.workspace, agent, cx);
            }
            DeferredDecision::Skip(reason) => {
                cx.global_mut::<DeferredRuns>().0.remove(&agent);
                eprintln!("scheduled start: agent {agent} run {} given up: {reason:?}",
                          deferred.run);
                record_outcome(agent, ScheduleOutcome::Skipped(deferred.run, reason), cx);
                note(agent,
                     deferred.workspace,
                     deferred.run,
                     now,
                     Note::GaveUp,
                     cx);
            }
        }
    }
}

/// What a note in the agent's conversation says about a scheduled run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Note {
    /// Waiting for the turn in progress to end.
    Deferred,
    /// Skipped: the session started or finished a turn at `since`.
    RecentlyActive { since: Timestamp },
    /// Skipped: the turn outlasted the cap, or the agent became busy in a way
    /// that does not end on its own.
    GaveUp,
}

impl Note {
    /// The note's text, with times in `now`'s zone.
    pub(super) fn text(self, run: Timestamp, now: &ZonedDateTime) -> String {
        let when = |at: Timestamp| {
            crate::schedule_text::when_text(&at.to_zoned_datetime(now.time_zone().clone()), now)
        };
        match self {
            Self::Deferred => {
                knot_core::l10n::t_with("agent.schedule_note_deferred", &[("time", &when(run))])
            }
            Self::RecentlyActive { since } => knot_core::l10n::t_with("agent.schedule_note_recent",
                                                                      &[("time", &when(run)),
                                                                        ("since", &when(since))]),
            Self::GaveUp => {
                let minutes = knot_core::consts::SCHEDULE_DEFER_CAP.as_mins().to_string();
                knot_core::l10n::t_with("agent.schedule_note_gave_up",
                                        &[("time", &when(run)), ("minutes", &minutes)])
            }
        }
    }
}
