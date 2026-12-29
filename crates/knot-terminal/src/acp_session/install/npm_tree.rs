//! The processes one npm call started, ended together (#628). Unix only;
//! Windows follows the tree with `taskkill /T` instead.
//!
//! `npm install` runs the packages' lifecycle scripts as its own children, so
//! killing npm alone leaves them running. npm is therefore spawned at the head
//! of a process group of its own, and the group is what gets killed.
//!
//! That group is also out of reach of whatever ends Knot: a Ctrl-C in the
//! launching terminal goes to Knot's group only, and exiting runs no
//! destructors. So every live group is recorded in [`RUNNING`], and the quit
//! paths end them through [`stop_running_npm`]. Closing that terminal is not
//! one of them: Knot leaves SIGHUP alone so that `nohup` works, and a running
//! npm call then finishes by itself.

use std::collections::BTreeSet;

use knot_processes::shell::{Signal, signal_group};
use parking_lot::Mutex;

/// The npm calls running now, app-wide.
pub(super) static RUNNING: NpmGroups = NpmGroups::new();

/// Kills every npm call still running, with the scripts it started. For the
/// quit paths; blocks for one `kill` per running call, and does nothing when
/// there are none.
pub fn stop_running_npm() {
    RUNNING.kill_all();
}

/// Process groups to kill if Knot exits, by the pid of the npm leading each.
pub(super) struct NpmGroups(Mutex<BTreeSet<u32>>);

impl NpmGroups {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(BTreeSet::new()))
    }

    fn kill_all(&self) {
        // Taken out first, so the lock is not held while `kill` runs.
        let groups = std::mem::take(&mut *self.0.lock());
        for leader in groups {
            signal_group(leader, Signal::Kill);
        }
    }

    /// Forgets `leader`'s group, reporting whether it was still recorded.
    fn forget(&self, leader: u32) -> bool {
        self.0.lock().remove(&leader)
    }
}

/// One npm call's process group, killed on drop unless the call
/// [finished](Self::finished).
///
/// Drop is what covers a cancelled call: a connect attempt gives up on a slow
/// install by dropping it, long before the install's own timeout.
pub(super) struct NpmTree {
    groups: &'static NpmGroups,
    leader: Option<u32>,
}

impl NpmTree {
    /// Records the group led by `leader`, which must have been spawned with
    /// `process_group(0)`.
    pub(super) fn new(groups: &'static NpmGroups, leader: Option<u32>) -> Self {
        if let Some(leader) = leader {
            groups.0.lock().insert(leader);
        }
        Self { groups, leader }
    }

    /// npm exited by itself: nothing is left to kill, and its pid may be
    /// reused from here on.
    pub(super) fn finished(mut self) {
        if let Some(leader) = self.leader.take() {
            self.groups.forget(leader);
        }
    }

    /// Kills the group without blocking the async caller, which drop does.
    pub(super) async fn kill(self) {
        // An error is a panic in the drop, already reported by the panic
        // hook, or the runtime shutting down before the closure ran, which
        // drops the closure and `self` with it.
        tokio::task::spawn_blocking(move || drop(self)).await
                                                       .unwrap_or_default();
    }
}

impl Drop for NpmTree {
    /// Blocks for one `kill`, a few milliseconds. Not handed to a thread: a
    /// cancelled call's npm is killed and reaped right after this returns,
    /// and signalling the group first is what keeps its pid from being reused
    /// in between.
    fn drop(&mut self) {
        if let Some(leader) = self.leader.take()
           && self.groups.forget(leader)
        {
            signal_group(leader, Signal::Kill);
        }
    }
}

#[cfg(test)]
mod tests;
