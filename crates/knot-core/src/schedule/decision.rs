//! What to do about a schedule right now: nothing, start, skip, or note a
//! missed run. A pure function of the schedule, the last run handled, the
//! clock and whether the agent is busy, so every rule in the spec's
//! scheduled-start requirements is testable without a window.

use jiff::{SignedDuration, Timestamp, ZonedDateTime};

use super::definition::Schedule;
use super::evaluate::previous_run;
use crate::consts::{SCHEDULE_DEFER_CAP, SCHEDULE_RECENT_ACTIVITY};

/// How late a run may be and still start: the Mac was asleep, or Knot was
/// launching. Older runs are missed. See the spec's "Missed runs run at most
/// once, and only when recent".
pub const GRACE: SignedDuration = SignedDuration::from_mins(10);

/// Why a due run did not start: each is work a new conversation would
/// discard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    TurnInProgress,
    PermissionPending,
    /// A question card is waiting for an answer (#430).
    QuestionPending,
    PromptQueued,
    /// It read a message and has not answered it (#405).
    OwesReply,
    /// The session started, or finished a turn, at `since` - within
    /// [`SCHEDULE_RECENT_ACTIVITY`] before the run (#553). It is in use, and
    /// a new conversation would replace one the user is working in.
    RecentlyActive {
        since: Timestamp,
    },
}

impl SkipReason {
    /// Whether a run that finds the agent busy for this reason waits for the
    /// turn to end rather than being skipped (#553): a turn in progress,
    /// including one waiting on a permission request or a question. The rest
    /// are not a turn that will end on its own.
    #[must_use]
    pub fn defers(self) -> bool {
        match self {
            Self::TurnInProgress | Self::PermissionPending | Self::QuestionPending => true,
            Self::PromptQueued | Self::OwesReply | Self::RecentlyActive { .. } => false,
        }
    }
}

/// The answer for one agent on one tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunDecision {
    /// No run has come due since the last one handled.
    NotDue,
    /// Start the agent for the run due at `run`.
    Start { run: ZonedDateTime },
    /// The run due at `run` waits for the turn in progress to end, then
    /// starts - see [`resolve_deferred`].
    Defer { run: ZonedDateTime },
    /// The run due at `run` is skipped, with the reason.
    Skip {
        run:    ZonedDateTime,
        reason: SkipReason,
    },
    /// The run due at `run` is too late to start.
    Missed { run: ZonedDateTime },
}

impl RunDecision {
    /// The run this decision handles, to record as handled so no later tick
    /// handles it again - including after a relaunch.
    #[must_use]
    pub fn handled(&self) -> Option<Timestamp> {
        match self {
            Self::NotDue => None,
            Self::Start { run }
            | Self::Defer { run }
            | Self::Skip { run, .. }
            | Self::Missed { run } => Some(run.timestamp()),
        }
    }
}

/// The decision for `schedule` at `now`.
///
/// Only the latest due run is considered, so at most one run is handled per
/// agent per tick and missed runs are never replayed in a batch. A run at or
/// before `last_handled` has been dealt with already.
///
/// `busy` is what would be discarded by starting now, if anything; a turn in
/// progress defers the run rather than skipping it ([`SkipReason::defers`]).
/// `last_active` is when the session last started or finished a turn, if it
/// has a session: within [`SCHEDULE_RECENT_ACTIVITY`] before the run, the run
/// is skipped (#553).
#[must_use]
pub fn decide(schedule: &Schedule, last_handled: Option<Timestamp>, now: &ZonedDateTime,
              busy: Option<SkipReason>, last_active: Option<Timestamp>)
              -> RunDecision {
    let Some(run) = previous_run(schedule, now)
    else {
        return RunDecision::NotDue;
    };
    if last_handled.is_some_and(|handled| run.timestamp() <= handled) {
        return RunDecision::NotDue;
    }
    if now.timestamp().duration_since(run.timestamp()) > GRACE {
        return RunDecision::Missed { run };
    }
    if let Some(reason) = busy {
        if reason.defers() {
            return RunDecision::Defer { run };
        }
        return RunDecision::Skip { run, reason };
    }
    if let Some(since) = last_active
       && run.timestamp().duration_since(since) <= SCHEDULE_RECENT_ACTIVITY
    {
        return RunDecision::Skip { run,
                                   reason: SkipReason::RecentlyActive { since } };
    }
    RunDecision::Start { run }
}

/// What to do on this tick with a run [`RunDecision::Defer`] held back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeferredDecision {
    /// The turn is still going and the cap has not passed.
    Wait,
    /// The turn ended: start the run now.
    Start,
    /// Give this occurrence up, for `reason`: the turn outlasted
    /// [`SCHEDULE_DEFER_CAP`], or the agent is now busy in a way that does
    /// not end on its own.
    Skip(SkipReason),
}

/// Whether a run due at `run`, deferred for a turn in progress, starts now.
///
/// It starts as soon as nothing is in the way. Recent activity does not skip
/// it: the run was due while the turn ran, and the user's own turn ending is
/// what it was waiting for.
#[must_use]
pub fn resolve_deferred(run: Timestamp, now: Timestamp, busy: Option<SkipReason>)
                        -> DeferredDecision {
    match busy {
        None => DeferredDecision::Start,
        Some(reason) if !reason.defers() => DeferredDecision::Skip(reason),
        Some(reason) if now.duration_since(run) > SCHEDULE_DEFER_CAP => {
            DeferredDecision::Skip(reason)
        }
        Some(_) => DeferredDecision::Wait,
    }
}
