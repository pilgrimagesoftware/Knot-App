//! Telling a sleep from a stalled timer by the two clocks (#621).

use std::time::{Duration, Instant};

use jiff::{SignedDuration, Timestamp};

use super::{Absence, Wakefulness};
use crate::consts::{MONOTONIC_EXCLUDES_SLEEP, SLEEP_DETECTION_SLACK};

const LAUNCH_SECOND: i64 = 1_765_843_200;

fn wall(seconds_after_launch: i64) -> Timestamp {
    Timestamp::from_second(LAUNCH_SECOND + seconds_after_launch).expect("in range")
}

/// Launched at `start`, then ticked once after `ran` of monotonic time and
/// `passed` of wall-clock time.
fn observed(ran: u64, passed: i64) -> Wakefulness {
    let start = Instant::now();
    let mut awake = Wakefulness::launched(start, wall(0));
    awake.observe(start + Duration::from_secs(ran), wall(passed));
    awake
}

#[test]
fn a_stalled_timer_keeps_knot_awake_since_launch() {
    // 25 minutes between ticks on both clocks: the timer stalled, nobody slept.
    let awake = observed(25 * 60, 25 * 60);
    assert_eq!(awake.awake_since, wall(0));
    assert_eq!(awake.absence, Absence::Unknown, "launch is the only break");
}

#[test]
fn a_sleep_restarts_the_awake_period_at_the_tick() {
    // The issue's evening: 50 minutes passed, of which 30 seconds awake.
    let awake = observed(30, 50 * 60);
    assert_eq!(awake.awake_since, wall(50 * 60));
    assert_eq!(awake.absence, Absence::Asleep);
}

#[test]
fn slack_below_the_threshold_is_not_a_sleep() {
    let slack = SignedDuration::try_from(SLEEP_DETECTION_SLACK).expect("small");
    let awake = observed(60, 60 + slack.as_secs());
    assert_eq!(awake.awake_since, wall(0), "exactly the slack is tolerated");
    let awake = observed(60, 60 + slack.as_secs() + 1);
    assert_eq!(awake.absence, Absence::Asleep, "one second more is a sleep");
}

#[test]
fn a_wall_clock_set_back_is_not_a_sleep() {
    let awake = observed(60, -3600);
    assert_eq!(awake.awake_since, wall(0));
    assert_eq!(awake.absence, Absence::Unknown);
}

#[test]
fn the_clock_carries_the_awake_period_only_where_the_platform_can_tell() {
    let awake = observed(30, 50 * 60);
    let now = wall(50 * 60).to_zoned_datetime(jiff::tz::TimeZone::UTC);
    let clock = awake.clock(now);
    assert_eq!(clock.awake_since,
               MONOTONIC_EXCLUDES_SLEEP.then_some(wall(50 * 60)));
    let expected = if MONOTONIC_EXCLUDES_SLEEP {
        Absence::Asleep
    }
    else {
        Absence::Unknown
    };
    assert_eq!(awake.absence(), expected);
}

/// A sleep, then a stalled timer: the stall is not a sleep, so Knot has
/// still been awake since the tick that ended the sleep.
#[test]
fn a_stall_after_a_sleep_keeps_the_awake_period_from_the_sleep() {
    let start = Instant::now();
    let mut awake = Wakefulness::launched(start, wall(0));
    // Slept: 50 minutes passed, 30 seconds of them awake.
    awake.observe(start + Duration::from_secs(30), wall(50 * 60));
    // Then stalled: 25 minutes on both clocks.
    awake.observe(start + Duration::from_secs(30 + 25 * 60), wall(75 * 60));
    assert_eq!(awake.awake_since, wall(50 * 60));
    assert_eq!(awake.absence, Absence::Asleep);
}
