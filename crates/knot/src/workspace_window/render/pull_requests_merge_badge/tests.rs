use knot_forge::{Mergeability, PullRequestStatus};

use super::MergeBadge;

const OPEN: [PullRequestStatus; 2] = [PullRequestStatus::Open, PullRequestStatus::Draft];

#[test]
fn an_open_conflicting_pull_request_shows_conflicts() {
    for status in OPEN {
        assert_eq!(MergeBadge::of(Some(status), Mergeability::Conflicting),
                   Some(MergeBadge::Conflicts),
                   "{status:?}");
    }
}

#[test]
fn an_open_pull_request_behind_its_base_shows_behind() {
    assert_eq!(MergeBadge::of(Some(PullRequestStatus::Open), Mergeability::Behind),
               Some(MergeBadge::Behind));
}

/// GitHub has not computed it yet: neither a conflict nor a clean bill.
#[test]
fn unknown_mergeability_shows_no_badge() {
    for status in OPEN {
        assert_eq!(MergeBadge::of(Some(status), Mergeability::Unknown), None);
    }
}

#[test]
fn a_mergeable_or_otherwise_blocked_pull_request_shows_no_badge() {
    for mergeable in [Mergeability::Mergeable,
                      Mergeability::Blocked,
                      Mergeability::ChecksRunning]
    {
        assert_eq!(MergeBadge::of(Some(PullRequestStatus::Open), mergeable),
                   None,
                   "{mergeable:?}");
    }
}

#[test]
fn a_decided_or_unfetched_pull_request_shows_no_badge() {
    for status in [Some(PullRequestStatus::Merged),
                   Some(PullRequestStatus::Closed),
                   None]
    {
        assert_eq!(MergeBadge::of(status, Mergeability::Conflicting),
                   None,
                   "{status:?}");
    }
}

#[test]
fn every_badge_has_a_label_and_a_tooltip() {
    for badge in [MergeBadge::Conflicts, MergeBadge::Behind] {
        for key in [badge.label_key(), badge.tooltip_key()] {
            assert_ne!(knot_core::l10n::t(key), key, "{key} resolves");
        }
    }
}
