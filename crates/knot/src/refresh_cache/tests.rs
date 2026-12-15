//! Unit tests for [`super`], against a value type neither user has, so what
//! is under test is the mechanism rather than either caller's semantics.
//!
//! The diff-stat and pull-request caches each test their own naming and
//! cadence on top of this.

use std::time::{Duration, Instant};

use super::RefreshCache;
use crate::consts::REFRESH_CLAIM_CEILING;

const ALWAYS: Duration = Duration::ZERO;
const NEVER: Duration = Duration::from_secs(3600);

fn cache() -> RefreshCache<String, u32> {
    RefreshCache::default()
}

#[test]
fn a_key_with_no_answer_yet_reads_as_absent() {
    let cache = cache();

    assert_eq!(cache.get(&"a".to_string()), None);
    assert!(cache.snapshot().is_empty());
}

#[test]
fn a_recorded_value_is_readable() {
    let mut cache = cache();

    cache.claim_refresh("a".to_string(), NEVER)
         .expect("claimed")
         .record(7);

    assert_eq!(cache.get(&"a".to_string()), Some(7));
}

/// Claiming marks the request before the answer arrives, so work slower than
/// a frame is not started once per frame until it returns.
#[test]
fn a_claim_in_flight_blocks_a_second_claim() {
    let mut cache = cache();

    let _in_flight = cache.claim_refresh("a".to_string(), NEVER)
                          .expect("claimed");

    assert!(cache.claim_refresh("a".to_string(), NEVER).is_none());
}

#[test]
fn a_value_older_than_the_max_age_is_claimed_again() {
    let mut cache = cache();
    cache.claim_refresh("a".to_string(), ALWAYS)
         .expect("claimed")
         .record(7);

    assert!(cache.claim_refresh("a".to_string(), ALWAYS).is_some());
}

/// The max age is the caller's, not the cache's: two callers of one cache
/// may want different cadences, and the same key asked under a longer age is
/// still fresh.
#[test]
fn freshness_is_judged_against_the_age_the_caller_passes() {
    let mut cache = cache();
    cache.claim_refresh("a".to_string(), NEVER)
         .expect("claimed")
         .record(7);

    assert!(cache.claim_refresh("a".to_string(), NEVER).is_none());
    assert!(cache.claim_refresh("a".to_string(), ALWAYS).is_some());
}

#[test]
fn only_a_different_value_flags_a_change() {
    let mut cache = cache();

    cache.claim_refresh("a".to_string(), ALWAYS)
         .expect("claimed")
         .record(7);
    assert!(cache.take_changed(), "the first answer is new");
    assert!(!cache.take_changed(), "reading the flag clears it");

    cache.claim_refresh("a".to_string(), ALWAYS)
         .expect("claimed")
         .record(7);
    assert!(!cache.take_changed(), "the same value must not repaint");

    cache.claim_refresh("a".to_string(), ALWAYS)
         .expect("claimed")
         .record(8);
    assert!(cache.take_changed());
}

/// The reason a refresh does not blank its row: the value is replaced when
/// the answer lands, never cleared when the work starts.
#[test]
fn a_claim_leaves_the_previous_value_in_place_until_it_is_recorded() {
    let mut cache = cache();
    cache.claim_refresh("a".to_string(), ALWAYS)
         .expect("claimed")
         .record(7);

    let in_flight = cache.claim_refresh("a".to_string(), ALWAYS)
                         .expect("claimed");
    assert_eq!(cache.get(&"a".to_string()),
               Some(7),
               "still showing the old value");

    in_flight.record(8);
    assert_eq!(cache.get(&"a".to_string()), Some(8));
}

/// A writer outliving its window must cost nothing: it holds the shared maps
/// and no reference back.
#[test]
fn a_writer_recording_after_its_cache_is_dropped_does_not_panic() {
    let mut cache = cache();
    let writer = cache.claim_refresh("a".to_string(), NEVER)
                      .expect("claimed");

    drop(cache);

    writer.record(7);
}

#[test]
fn forgetting_a_key_drops_its_value_and_its_request_time() {
    let mut cache = cache();
    cache.claim_refresh("a".to_string(), NEVER)
         .expect("claimed")
         .record(7);

    cache.forget(&"a".to_string());

    assert_eq!(cache.get(&"a".to_string()), None);
    assert!(cache.claim_refresh("a".to_string(), NEVER).is_some(),
            "a forgotten key is asked for again rather than staying fresh");
}

/// Without this, every key a window has ever shown keeps an entry for the
/// window's whole life - including ones that no longer exist.
#[test]
fn retain_drops_every_key_the_predicate_rejects() {
    let mut cache = cache();
    for key in ["a", "b", "c"] {
        cache.claim_refresh(key.to_string(), NEVER)
             .expect("claimed")
             .record(1);
    }

    cache.retain(|key| key == "b");

    assert_eq!(cache.snapshot().keys().cloned().collect::<Vec<_>>(),
               vec!["b".to_string()]);
    assert!(cache.claim_refresh("a".to_string(), NEVER).is_some(),
            "a dropped key's request time went with it");
}

/// `holds` answers from what has landed, and a key with nothing recorded
/// holds nothing - not even for a predicate that accepts everything.
#[test]
fn holds_tests_the_recorded_value_and_only_that() {
    let mut cache = cache();
    cache.claim_refresh("a".to_string(), NEVER)
         .expect("claimed")
         .record(7);

    assert!(cache.holds(&"a".to_string(), |value| *value == 7));
    assert!(!cache.holds(&"a".to_string(), |value| *value == 8));
    assert!(!cache.holds(&"b".to_string(), |_| true));
}

/// Refresh now: every key claims again at once, and the value it will
/// replace is still there to draw until the new one lands.
#[test]
fn marking_stale_reclaims_every_key_and_keeps_its_value() {
    let mut cache = cache();
    cache.claim_refresh("a".to_string(), NEVER)
         .expect("claimed")
         .record(7);
    assert!(cache.claim_refresh("a".to_string(), NEVER).is_none());

    cache.mark_all_stale();

    assert_eq!(cache.get(&"a".to_string()), Some(7));
    assert!(cache.claim_refresh("a".to_string(), NEVER).is_some());
}

/// #210: a fold reads every cached value under the lock - a total without a
/// copy - and sees a value recorded after the last fold.
#[test]
fn a_fold_totals_every_value_and_sees_a_new_one() {
    let mut cache: RefreshCache<&str, Vec<u32>> = RefreshCache::default();
    let age = std::time::Duration::from_secs(60);
    cache.claim_refresh("a", age)
         .expect("a claim")
         .record(vec![1, 2]);
    cache.claim_refresh("b", age)
         .expect("a claim")
         .record(vec![3]);

    assert_eq!(cache.fold(0, |total, values| total + values.len()), 3);

    cache.mark_all_stale();
    cache.claim_refresh("a", age)
         .expect("a claim")
         .record(Vec::new());
    assert_eq!(cache.fold(0, |total, values| total + values.len()), 1);
}

/// #566: work slower than its max age is not started again while the first
/// copy still runs - the age alone used to decide, so a slow `git diff` was
/// started anew every max age until one returned.
#[test]
fn a_claim_in_flight_blocks_a_second_claim_past_its_max_age() {
    let mut cache = cache();

    let in_flight = cache.claim_refresh("a".to_string(), ALWAYS)
                         .expect("claimed");
    assert!(cache.claim_refresh("a".to_string(), ALWAYS).is_none());

    in_flight.record(7);
    assert!(cache.claim_refresh("a".to_string(), ALWAYS).is_some(),
            "claimable again once the answer lands");
}

/// The work panicked or never ran: its claim must not read as in flight for
/// good, or the key would never be fetched again.
#[test]
fn a_writer_dropped_unrecorded_releases_its_claim() {
    let mut cache = cache();

    drop(cache.claim_refresh("a".to_string(), ALWAYS)
              .expect("claimed"));

    assert!(cache.claim_refresh("a".to_string(), ALWAYS).is_some());
}

/// An agent moved to another folder: the old folder's answer, still on its
/// way, must not land over the new folder's.
#[test]
fn an_answer_for_a_forgotten_claim_is_dropped() {
    let mut cache = cache();
    let old = cache.claim_refresh("a".to_string(), NEVER)
                   .expect("claimed");

    cache.forget(&"a".to_string());
    let new = cache.claim_refresh("a".to_string(), NEVER)
                   .expect("a forgotten key is claimable at once");
    new.record(2);
    old.record(1);

    assert_eq!(cache.get(&"a".to_string()), Some(2));
}

#[test]
fn a_late_answer_after_a_forget_leaves_the_key_empty_and_unchanged() {
    let mut cache = cache();
    let old = cache.claim_refresh("a".to_string(), NEVER)
                   .expect("claimed");

    cache.forget(&"a".to_string());
    old.record(1);

    assert_eq!(cache.get(&"a".to_string()), None);
    assert!(!cache.take_changed(), "a dropped answer is not a change");
}

/// A dropped superseded writer must not release the claim that replaced it.
#[test]
fn dropping_a_superseded_writer_keeps_the_current_claim() {
    let mut cache = cache();
    let old = cache.claim_refresh("a".to_string(), NEVER)
                   .expect("claimed");
    cache.forget(&"a".to_string());
    let _current = cache.claim_refresh("a".to_string(), ALWAYS)
                        .expect("claimed");

    drop(old);

    assert!(cache.claim_refresh("a".to_string(), ALWAYS).is_none(),
            "the current claim is still in flight");
}

/// Refresh now with a claim still out: the key is not claimed a second time
/// while that answer is on its way, and is claimed at once after it lands
/// rather than waiting out its max age.
#[test]
fn marking_stale_waits_for_a_claim_in_flight_then_reclaims() {
    let mut cache = cache();
    let in_flight = cache.claim_refresh("a".to_string(), NEVER)
                         .expect("claimed");

    cache.mark_all_stale();
    assert!(cache.claim_refresh("a".to_string(), NEVER).is_none(),
            "the first claim is still in flight");

    in_flight.record(7);
    assert!(cache.claim_refresh("a".to_string(), NEVER).is_some(),
            "stale, and nothing in flight any more");
}

/// A key `retain` drops loses its claim in flight too: the late answer is
/// discarded and the key stays empty, while a kept key's answer still lands.
#[test]
fn retain_drops_a_rejected_keys_claim_so_its_late_answer_is_discarded() {
    let mut cache = cache();
    let dropped = cache.claim_refresh("a".to_string(), NEVER)
                       .expect("claimed");
    let kept = cache.claim_refresh("b".to_string(), NEVER)
                    .expect("claimed");

    cache.retain(|key| key == "b");
    dropped.record(1);
    kept.record(2);

    assert_eq!(cache.get(&"a".to_string()), None, "a's answer was dropped");
    assert_eq!(cache.get(&"b".to_string()), Some(2));
}

/// A claim whose writer never records nor drops - a hung job - holds its key
/// only until the ceiling (#600). Until then the key stays claimed; after it
/// a new claim goes out, and the abandoned writer's late answer is dropped
/// rather than written over the new one.
#[test]
fn a_claim_older_than_the_ceiling_is_abandoned_and_its_late_answer_dropped() {
    let mut cache = cache();
    let start = Instant::now();
    let hung = cache.claim_refresh_at("a".to_string(), ALWAYS, start)
                    .expect("claimed");

    let just_before = start + REFRESH_CLAIM_CEILING.saturating_sub(Duration::from_secs(1));
    assert!(cache.claim_refresh_at("a".to_string(), ALWAYS, just_before)
                 .is_none(),
            "a claim inside the ceiling is still in flight");

    let past = start + REFRESH_CLAIM_CEILING;
    let fresh = cache.claim_refresh_at("a".to_string(), ALWAYS, past)
                     .expect("the hung claim is abandoned");

    hung.record(1);
    assert_eq!(cache.get(&"a".to_string()),
               None,
               "the abandoned writer may not record");
    assert!(cache.is_in_flight(&"a".to_string()),
            "nor end the claim that replaced it");

    fresh.record(2);
    assert_eq!(cache.get(&"a".to_string()), Some(2));
}

/// Dropping an abandoned writer is the other way it ends: that must not
/// release the claim that replaced it either.
#[test]
fn dropping_an_abandoned_writer_leaves_the_new_claim_in_flight() {
    let mut cache = cache();
    let start = Instant::now();
    let hung = cache.claim_refresh_at("a".to_string(), ALWAYS, start)
                    .expect("claimed");
    let _fresh = cache.claim_refresh_at("a".to_string(), ALWAYS, start + REFRESH_CLAIM_CEILING)
                      .expect("the hung claim is abandoned");

    drop(hung);

    assert!(cache.is_in_flight(&"a".to_string()));
}
