//! The line a skipped scheduled run adds to the agent's conversation (#553),
//! so the user sees in the conversation itself why it was not restarted.

use jiff::{Timestamp, ZonedDateTime};
use knot_core::schedule::SkipReason;

/// What a note says about a skipped run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Note {
    /// A turn was in progress, or waiting on a permission request or a
    /// question.
    Busy,
    /// The session started or finished a turn at `since`.
    RecentlyActive { since: Timestamp },
}

impl Note {
    /// The note for a run skipped for `reason`, if that reason gets one: the
    /// ones about the conversation itself. A hold, a queued prompt or an owed
    /// reply is shown in the sidebar only.
    pub(super) fn for_skip(reason: SkipReason) -> Option<Self> {
        match reason {
            SkipReason::TurnInProgress
            | SkipReason::PermissionPending
            | SkipReason::QuestionPending => Some(Self::Busy),
            SkipReason::RecentlyActive { since } => Some(Self::RecentlyActive { since }),
            SkipReason::Held | SkipReason::PromptQueued | SkipReason::OwesReply => None,
        }
    }

    /// The note's text, with times in `now`'s zone.
    pub(super) fn text(self, run: Timestamp, now: &ZonedDateTime) -> String {
        let when = |at: Timestamp| {
            crate::schedule_text::when_text(&at.to_zoned_datetime(now.time_zone().clone()), now)
        };
        match self {
            Self::Busy => {
                knot_core::l10n::t_with("agent.schedule_note_busy", &[("time", &when(run))])
            }
            Self::RecentlyActive { since } => knot_core::l10n::t_with("agent.schedule_note_recent",
                                                                      &[("time", &when(run)),
                                                                        ("since", &when(since))]),
        }
    }
}
