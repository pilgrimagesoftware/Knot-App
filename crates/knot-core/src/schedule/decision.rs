//! What to do about a schedule right now: nothing, start, skip, or note a
//! missed run. A pure function of the schedule, the last run handled, the
//! clock and whether the agent is busy, so every rule in the spec's
//! scheduled-start requirements is testable without a window.

use jiff::{SignedDuration, Timestamp, ZonedDateTime};

use super::definition::Schedule;
use super::evaluate::previous_run;
use crate::consts::SCHEDULE_RECENT_ACTIVITY;

/// How late a run may be and still start: the computer was asleep, or Knot was
/// launching. Older runs are missed. See the spec's "Missed runs run at most
/// once, and only when recent".
pub const GRACE: SignedDuration = SignedDuration::from_mins(10);

/// When a tick happens, and since when Knot has been running on an awake
/// computer to see runs come due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clock {
    /// The time of the tick.
    pub now:         ZonedDateTime,
    /// Since when Knot has run without the computer sleeping, if known (#621).
    /// A run due at or after it came due while Knot was running and the
    /// computer was awake, so a tick more than [`GRACE`] after it means the
    /// timer stalled - not that Knot was away - and the run is not missed.
    /// `None` is unknown: every run more than [`GRACE`] late is missed.
    pub awake_since: Option<Timestamp>,
}

impl Clock {
    /// A tick at `now`, with no knowledge of when Knot was awake.
    #[must_use]
    pub const fn at(now: ZonedDateTime) -> Self {
        Self { now,
               awake_since: None }
    }

    /// The same tick, knowing Knot has been awake since `since`.
    #[must_use]
    pub const fn awake_since(mut self, since: Timestamp) -> Self {
        self.awake_since = Some(since);
        self
    }

    /// Whether the run due at `run` is too late to start: more than
    /// [`GRACE`] ago, and not while Knot was awake to see it.
    fn missed(&self, run: Timestamp) -> bool {
        let seen_on_time = self.awake_since.is_some_and(|since| run >= since);
        self.now.timestamp().duration_since(run) > GRACE && !seen_on_time
    }
}

/// Why a due run did not start: each is work a new conversation would
/// discard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// The user is holding it while they read its conversation (#589).
    Held,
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

/// The answer for one agent on one tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunDecision {
    /// No run has come due since the last one handled.
    NotDue,
    /// Start the agent for the run due at `run`.
    Start { run: ZonedDateTime },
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
            Self::Start { run } | Self::Skip { run, .. } | Self::Missed { run } => {
                Some(run.timestamp())
            }
        }
    }
}

/// The decision for `schedule` at `clock.now`.
///
/// Only the latest due run is considered, so at most one run is handled per
/// agent per tick and missed runs are never replayed in a batch. A run at or
/// before `last_handled` has been dealt with already. A run more than
/// [`GRACE`] late is missed, unless [`Clock::awake_since`] shows Knot was
/// running on an awake computer when it came due (#621).
///
/// `busy` is what would be discarded by starting now, if anything - a turn
/// in progress included, which skips the run rather than waiting for the turn
/// (#553: a start when it ended would replace the conversation all the same).
/// `last_active` is when a live session last started or finished a turn:
/// within [`SCHEDULE_RECENT_ACTIVITY`] before the run, the run is skipped.
#[must_use]
pub fn decide(schedule: &Schedule, last_handled: Option<Timestamp>, clock: &Clock,
              busy: Option<SkipReason>, last_active: Option<Timestamp>)
              -> RunDecision {
    let Some(run) = previous_run(schedule, &clock.now)
    else {
        return RunDecision::NotDue;
    };
    if last_handled.is_some_and(|handled| run.timestamp() <= handled) {
        return RunDecision::NotDue;
    }
    if clock.missed(run.timestamp()) {
        return RunDecision::Missed { run };
    }
    if let Some(reason) = busy {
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
