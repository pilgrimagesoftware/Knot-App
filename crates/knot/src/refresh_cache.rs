//! The claim-refresh cache: a value the UI wants, computed somewhere that
//! must not run on the render path.
//!
//! GPUI re-renders on every keystroke, so anything a render computes runs at
//! that rate. A subprocess there is how the workspace window's header once
//! ran typing at the speed of `git`.
//!
//! The shape that answers it: a render asks the cache for what it already
//! has, and separately asks it to refresh what has aged out. Claiming hands
//! back a writer and marks the request immediately, so slow work cannot be
//! asked for twice; the work runs off the main thread and a later frame draws
//! the answer. The cache owns the values, the per-key request times and the
//! "something changed" flag. *How* the work gets off the main thread is the
//! caller's business, because the windows differ there - the workspace window
//! has a tokio runtime and a poll that redraws it, the command center has
//! neither and spawns through GPUI instead.
//!
//! Generic over the key and the value because there are two of these now:
//! `diff_stats` keys agents by id, `pull_request_state` keys pull requests by
//! URL. The polling and dirty-flag discipline is the same either way, and a
//! second hand-written copy is how one of them ends up subtly different.
//!
//! The maximum age is passed to [`RefreshCache::claim_refresh`] rather than
//! held here: it is a property of what is being refreshed, and the caller is
//! what knows its own cadence.
//!
//! A claim stays *in flight* until its writer records or is dropped, and no
//! second claim for that key is handed out meanwhile, however old the value
//! gets (#566). Age alone used to decide: work slower than the max age - a
//! `git diff` on a busy machine - was started again every max age while the
//! first copy still ran, so the slower the work, the more copies of it ran.
//! Each claim is numbered, and only the key's current claim may record: once
//! a key is forgotten, an answer still on its way is for something no longer
//! asked about - the folder an agent just left - and is dropped rather than
//! written over the new one.
//!
//! A claim older than [`consts::REFRESH_CLAIM_CEILING`] is treated as
//! abandoned, and the next claim for its key goes ahead (#600): the writer
//! is the only thing that ends a claim, and a job that hangs without
//! dropping it would otherwise freeze the key until Knot restarts. The
//! abandoned writer's answer, if it ever comes, fails the claim-number check
//! like any other superseded one.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::consts;

/// Last known value per key, and when each was last requested.
pub(crate) struct RefreshCache<K, V> {
    shared:     Arc<Mutex<Shared<K, V>>>,
    /// Main-thread only: when each key's value was last *requested*, so the
    /// refresh runs on a cadence rather than once per render.
    requested:  BTreeMap<K, Instant>,
    dirty:      Arc<AtomicBool>,
    /// The number the next claim gets. Main-thread only, like `requested`.
    next_claim: u64,
}

/// What the cache and its writers share: the values, and which claim per
/// key is still out. One lock, so a writer checks its claim and writes its
/// value as one step.
struct Shared<K, V> {
    values:    BTreeMap<K, V>,
    in_flight: BTreeMap<K, Claim>,
}

/// One claim handed out: its number, which decides whether its writer may
/// record, and when it was handed out, which decides when it is abandoned.
struct Claim {
    number: u64,
    at:     Instant,
}

impl<K: Ord, V> Shared<K, V> {
    /// Ends `claim` on `key`, returning whether it was still the key's
    /// current claim - false for one that was forgotten or superseded.
    fn release(&mut self, key: &K, claim: u64) -> bool {
        if self.in_flight
               .get(key)
               .is_some_and(|out| out.number == claim)
        {
            self.in_flight.remove(key);
            true
        }
        else {
            false
        }
    }
}

// Derived `Default` would demand `K: Default` and `V: Default`, which neither
// map needs - an empty cache is empty whatever it holds.
impl<K, V> Default for RefreshCache<K, V> {
    fn default() -> Self {
        Self { shared:     Arc::new(Mutex::new(Shared { values:    BTreeMap::new(),
                                                        in_flight: BTreeMap::new(), })),
               requested:  BTreeMap::new(),
               dirty:      Arc::new(AtomicBool::new(false)),
               next_claim: 0, }
    }
}

impl<K: Ord + Clone, V: Clone + PartialEq> RefreshCache<K, V> {
    /// Claims a refresh of `key` if its value is older than `max_age` and
    /// no earlier claim for it is still in flight.
    ///
    /// Returns the writer the caller hands to whatever does the work, or
    /// `None` when the cached value is still fresh or still being fetched -
    /// the common case, since this is asked once per key per frame. Claiming
    /// marks the request immediately, so slow work cannot be asked for twice.
    ///
    /// The work behind a writer should be bounded - the `git` and forge
    /// runners are, through their timeout and kill. A claim still out after
    /// [`consts::REFRESH_CLAIM_CEILING`] is taken as abandoned, and this
    /// hands out a new one; the old writer can no longer record.
    pub(crate) fn claim_refresh(&mut self, key: K, max_age: Duration)
                                -> Option<RefreshWriter<K, V>> {
        self.claim_refresh_at(key, max_age, Instant::now())
    }

    /// [`Self::claim_refresh`] as of `now`, so a test can age a claim past
    /// the ceiling without sleeping through it.
    fn claim_refresh_at(&mut self, key: K, max_age: Duration, now: Instant)
                        -> Option<RefreshWriter<K, V>> {
        let fresh = self.requested
                        .get(&key)
                        .is_some_and(|at| now.saturating_duration_since(*at) < max_age);
        if fresh {
            return None;
        }
        let claim = self.next_claim;
        {
            let mut shared = self.shared.lock();
            let live =
                shared.in_flight
                      .get(&key)
                      .is_some_and(|out| {
                          now.saturating_duration_since(out.at) < consts::REFRESH_CLAIM_CEILING
                      });
            if live {
                return None;
            }
            shared.in_flight.insert(key.clone(),
                                    Claim { number: claim,
                                            at:     now, });
        }
        self.next_claim = self.next_claim.wrapping_add(1);
        self.requested.insert(key.clone(), now);
        Some(RefreshWriter { key,
                             claim,
                             shared: Arc::clone(&self.shared),
                             dirty: Arc::clone(&self.dirty),
                             released: false })
    }

    /// Forget when every key was last requested, keeping every value, so each
    /// key's next [`Self::claim_refresh`] succeeds whatever its age while the
    /// value it replaces goes on being drawn. Forgetting the values instead
    /// would blank every row until its answer landed.
    ///
    /// A claim already in flight is left to land; the key is claimed again
    /// on the first frame after it does.
    pub(crate) fn mark_all_stale(&mut self) {
        self.requested.clear();
    }

    /// One key's cached value, or `None` when no answer has landed yet.
    ///
    /// A value type that is itself an `Option` therefore has two levels, and
    /// they mean different things: the outer one is whether an answer has
    /// landed at all, the inner one what that answer was. A caller that
    /// conflates them leaves a finished "there is nothing here" on
    /// "loading…" forever.
    pub(crate) fn get(&self, key: &K) -> Option<V> {
        self.shared.lock().values.get(key).cloned()
    }

    /// Whether `key` has a cached value that `predicate` accepts.
    ///
    /// A read that does not clone, for a caller that asks something of every
    /// key each frame - whether an answer is final, say - and needs only a
    /// yes or no.
    pub(crate) fn holds(&self, key: &K, predicate: impl FnOnce(&V) -> bool) -> bool {
        self.shared.lock().values.get(key).is_some_and(predicate)
    }

    /// Folds every cached value into one answer under the lock, without
    /// copying any of them - for a render that needs a total, not the
    /// values (#210's counts: an issue page holds up to 100 issues).
    /// `step` runs with the lock held, so it must not block or lock again.
    pub(crate) fn fold<A>(&self, init: A, step: impl FnMut(A, &V) -> A) -> A {
        self.shared.lock().values.values().fold(init, step)
    }

    /// Every cached value, copied out so a render can read them without
    /// holding the lock across the element tree it builds.
    pub(crate) fn snapshot(&self) -> BTreeMap<K, V> {
        self.shared.lock().values.clone()
    }

    /// Whether a claim for `key` is out and has not recorded yet - for a
    /// test's wait, which must tell slow work from no work.
    #[cfg(test)]
    pub(crate) fn is_in_flight(&self, key: &K) -> bool {
        self.shared.lock().in_flight.contains_key(key)
    }

    /// Whether a refresh has landed since this was last asked, clearing the
    /// flag. For the poll that decides whether to redraw.
    pub(crate) fn take_changed(&self) -> bool {
        self.dirty.swap(false, Ordering::SeqCst)
    }

    /// Drops everything remembered about `key`, including its claim in
    /// flight: that answer is discarded when it lands, and the key can be
    /// claimed again at once.
    ///
    /// Both maps are written from the render path, so without this every key
    /// the window has ever shown keeps an entry for the window's whole life -
    /// including ones that no longer exist.
    pub(crate) fn forget(&mut self, key: &K) {
        {
            let mut shared = self.shared.lock();
            shared.values.remove(key);
            shared.in_flight.remove(key);
        }
        self.requested.remove(key);
    }

    /// Drops everything about every key the predicate rejects.
    pub(crate) fn retain(&mut self, keep: impl Fn(&K) -> bool) {
        {
            let mut shared = self.shared.lock();
            shared.values.retain(|key, _| keep(key));
            shared.in_flight.retain(|key, _| keep(key));
        }
        self.requested.retain(|key, _| keep(key));
    }
}

/// The write half of one claimed refresh, sent to whatever thread does the
/// work. Carries no reference back to the window, so a refresh outliving its
/// window costs nothing.
///
/// Dropping it unrecorded - the work panicked, or its runtime shut down
/// before running it - releases the claim, so the key is fetched again once
/// its max age passes instead of reading as in flight for good.
///
/// `K: Ord` on the struct, not only its impls: `Drop` must be implemented
/// for exactly the struct's bounds, and releasing a claim looks the key up.
pub(crate) struct RefreshWriter<K: Ord, V> {
    key:      K,
    claim:    u64,
    shared:   Arc<Mutex<Shared<K, V>>>,
    dirty:    Arc<AtomicBool>,
    released: bool,
}

impl<K: Ord + Clone, V: PartialEq> RefreshWriter<K, V> {
    /// Records the result, flagging the cache as changed only when it
    /// actually differs - a value that came back the same must not cost a
    /// repaint, which is most refreshes. A result for a claim that has been
    /// forgotten since is dropped.
    pub(crate) fn record(mut self, value: V) {
        self.released = true;
        let mut shared = self.shared.lock();
        if !shared.release(&self.key, self.claim) {
            return;
        }
        let changed = shared.values.get(&self.key) != Some(&value);
        shared.values.insert(self.key.clone(), value);
        drop(shared);
        if changed {
            self.dirty.store(true, Ordering::SeqCst);
        }
    }
}

impl<K: Ord, V> Drop for RefreshWriter<K, V> {
    fn drop(&mut self) {
        if !self.released {
            self.shared.lock().release(&self.key, self.claim);
        }
    }
}

#[cfg(test)]
mod tests;
