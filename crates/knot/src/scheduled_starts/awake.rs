//! Whether Knot has been awake to see scheduled runs come due (#621).
//!
//! A run more than `GRACE` late is missed when the computer slept through
//! it, but not when Knot was running and the ticker's timer was merely late
//! (App Nap and timer coalescing can stall it while the screen is locked).
//! The two look alike on the wall clock; they differ on the monotonic clock,
//! which stops while the computer sleeps. This module compares the two
//! between ticks. It owns no timer: the ticker calls [`Wakefulness::observe`]
//! on each tick.

use std::time::Instant;

use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use knot_core::schedule::Clock;

use crate::consts::{MONOTONIC_EXCLUDES_SLEEP, SLEEP_DETECTION_SLACK};

/// Why Knot did not see a missed run come due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Absence {
    /// The computer slept through it.
    Asleep,
    /// Knot was not running, or the platform cannot tell a sleep from a
    /// stall.
    Unknown,
}

/// Since when Knot has been awake, kept from tick to tick.
#[derive(Debug, Clone, Copy)]
pub(super) struct Wakefulness {
    /// Both clocks at the previous observation.
    last:        (Instant, Timestamp),
    /// The earliest time from which Knot has been awake without a break.
    awake_since: Timestamp,
    /// What the break before `awake_since` was.
    absence:     Absence,
}

impl Wakefulness {
    /// Knot launched with the clocks reading `monotonic` and `wall`. What
    /// came before is unknown: Knot was not running.
    pub(super) const fn launched(monotonic: Instant, wall: Timestamp) -> Self {
        Self { last:        (monotonic, wall),
               awake_since: wall,
               absence:     Absence::Unknown, }
    }

    /// Records a tick with the clocks reading `monotonic` and `wall`. If
    /// noticeably more wall-clock time passed than monotonic time, the
    /// computer slept in between, and Knot has been awake only since now.
    ///
    /// Since now, not since the monotonic time that did pass (`wall - ran`):
    /// the monotonic clock says how long Knot was awake between the ticks,
    /// not when, so a run due in an awake but stalled stretch before the
    /// sleep is labelled [`Absence::Asleep`] and missed. That is deliberate.
    /// Moving `awake_since` back by `ran` would also cover runs that came due
    /// while the computer slept, and start them however late.
    pub(super) fn observe(&mut self, monotonic: Instant, wall: Timestamp) {
        let (last_monotonic, last_wall) = self.last;
        let signed = |duration| SignedDuration::try_from(duration).unwrap_or(SignedDuration::MAX);
        let ran = signed(monotonic.saturating_duration_since(last_monotonic));
        // A wall clock set back gives a negative difference: not a sleep.
        let slept = wall.duration_since(last_wall)
                        .checked_sub(ran)
                        .is_some_and(|unaccounted| unaccounted > signed(SLEEP_DETECTION_SLACK));
        if slept {
            self.awake_since = wall;
            self.absence = Absence::Asleep;
        }
        self.last = (monotonic, wall);
    }

    /// The clock for a tick at `now`, carrying since when Knot has been
    /// awake where the platform's monotonic clock can tell.
    pub(super) fn clock(&self, now: ZonedDateTime) -> Clock {
        let clock = Clock::at(now);
        if MONOTONIC_EXCLUDES_SLEEP {
            clock.awake_since(self.awake_since)
        }
        else {
            clock
        }
    }

    /// Why a run missed on this tick was not seen.
    pub(super) const fn absence(&self) -> Absence {
        if MONOTONIC_EXCLUDES_SLEEP {
            self.absence
        }
        else {
            Absence::Unknown
        }
    }
}

#[cfg(test)]
mod tests;
