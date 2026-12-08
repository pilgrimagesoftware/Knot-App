//! #553: a scheduled run never restarts a session the user is working in. A
//! turn in progress defers the run until it ends (capped); a session that
//! started or finished a turn shortly before the run skips it; a session idle
//! for longer is reactivated as configured.

use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};

use super::*;
use crate::consts::{SCHEDULE_DEFER_CAP, SCHEDULE_RECENT_ACTIVITY};

fn la(hour: i8, minute: i8, second: i8) -> ZonedDateTime {
    date(2026, 12, 4).at(hour, minute, second, 0)
                     .to_zoned_datetime(TimeZone::get("America/Los_Angeles").expect("tzdb has LA"))
                     .expect("a valid local time")
}

fn daily_8() -> Schedule {
    "daily 08:00".parse().expect("parses")
}

fn ts(hour: i8, minute: i8, second: i8) -> Timestamp {
    la(hour, minute, second).timestamp()
}

/// The issue's timeline, from `knot.log` on 2026-12-04 (local time): the
/// session was started by hand at 07:53:30, its startup prompt's turn ended
/// at 07:57:50, and the 08:00 run was decided at 08:00:03 with nothing in
/// progress. It is skipped, naming when the session was last active.
#[test]
fn the_reported_timeline_is_skipped_as_recently_active() {
    let decision = decide(&daily_8(), None, &la(8, 0, 3), None, Some(ts(7, 57, 50)));

    assert_eq!(decision,
               RunDecision::Skip { run:    la(8, 0, 0),
                                   reason: SkipReason::RecentlyActive { since: ts(7, 57, 50), }, });
}

/// A session idle for longer than the window is reactivated, as configured.
#[test]
fn a_session_idle_for_over_half_an_hour_is_started() {
    let decision = decide(&daily_8(), None, &la(8, 0, 3), None, Some(ts(7, 29, 0)));

    assert!(matches!(decision, RunDecision::Start { .. }),
            "{decision:?}");
}

/// The window is inclusive at its edge and no wider.
#[test]
fn the_recent_activity_window_ends_at_its_constant() {
    let run = la(8, 0, 0);
    let edge = run.timestamp() - SCHEDULE_RECENT_ACTIVITY;
    let past_edge = edge - SignedDuration::from_secs(1);

    assert!(matches!(decide(&daily_8(), None, &run, None, Some(edge)),
                     RunDecision::Skip { reason: SkipReason::RecentlyActive { .. },
                                         .. }));
    assert!(matches!(decide(&daily_8(), None, &run, None, Some(past_edge)),
                     RunDecision::Start { .. }));
    assert_eq!(SCHEDULE_RECENT_ACTIVITY, SignedDuration::from_mins(30));
}

/// Activity after the run's time - a run decided a little late - counts too.
#[test]
fn activity_after_the_due_time_also_skips() {
    let decision = decide(&daily_8(), None, &la(8, 2, 0), None, Some(ts(8, 1, 0)));

    assert!(matches!(decision,
                     RunDecision::Skip { reason: SkipReason::RecentlyActive { .. },
                                         .. }));
}

/// A turn in progress defers rather than skips, even when the session is
/// also recently active: the turn decides.
#[test]
fn a_turn_in_progress_defers_even_when_recently_active() {
    for busy in [SkipReason::TurnInProgress,
                 SkipReason::PermissionPending,
                 SkipReason::QuestionPending]
    {
        let decision = decide(&daily_8(),
                              None,
                              &la(8, 0, 3),
                              Some(busy),
                              Some(ts(7, 59, 0)));
        assert_eq!(decision,
                   RunDecision::Defer { run: la(8, 0, 0) },
                   "{busy:?}");
    }
}

/// A deferred run starts once nothing is in the way - recent activity does
/// not skip it, since the turn ending is what it waited for.
#[test]
fn a_deferred_run_starts_when_the_turn_ends() {
    let run = ts(8, 0, 0);

    assert_eq!(resolve_deferred(run, ts(8, 10, 0), Some(SkipReason::TurnInProgress)),
               DeferredDecision::Wait);
    assert_eq!(resolve_deferred(run, ts(8, 12, 0), None),
               DeferredDecision::Start);
}

/// A turn that outlasts the cap gives the occurrence up.
#[test]
fn a_deferred_run_is_skipped_after_the_cap() {
    let run = ts(8, 0, 0);
    let at_cap = run + SCHEDULE_DEFER_CAP;
    let past_cap = at_cap + SignedDuration::from_secs(1);

    assert_eq!(resolve_deferred(run, at_cap, Some(SkipReason::TurnInProgress)),
               DeferredDecision::Wait);
    assert_eq!(resolve_deferred(run, past_cap, Some(SkipReason::TurnInProgress)),
               DeferredDecision::Skip(SkipReason::TurnInProgress));
    assert_eq!(SCHEDULE_DEFER_CAP, SignedDuration::from_mins(30));
}

/// Busy in a way that does not end on its own - a queued prompt, an owed
/// reply - gives the occurrence up at once.
#[test]
fn a_deferred_run_is_skipped_for_work_that_does_not_end_by_itself() {
    let run = ts(8, 0, 0);

    assert_eq!(resolve_deferred(run, ts(8, 1, 0), Some(SkipReason::OwesReply)),
               DeferredDecision::Skip(SkipReason::OwesReply));
}
