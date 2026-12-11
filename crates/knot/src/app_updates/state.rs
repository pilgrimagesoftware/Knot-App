//! What the updater knows: the last result, and what checks with.

use std::sync::Arc;

use gpui_kit::Global;
use knot_update::{CheckOutcome, Checked, Feed, Transport, UpdateError, Version};
use time::OffsetDateTime;

use super::check::Trigger;
use super::install_method::InstallMethod;

/// Runs one check. [`Feed`] is the real one; tests answer from memory.
pub(crate) trait Checker: Send + Sync {
    fn check(&self, running: &Version) -> knot_update::Result<CheckOutcome>;
}

impl<T: Transport> Checker for Feed<T> {
    fn check(&self, running: &Version) -> knot_update::Result<CheckOutcome> {
        Feed::check(self, running, OffsetDateTime::now_utc())
    }
}

/// Where the updater stands (design D10).
#[derive(Debug, Clone)]
pub(crate) enum UpdateState {
    Idle,
    Checking,
    /// No key built in, or no `latest.json` published: not an error.
    NotPublished,
    /// The feed's newest release isn't newer than the running one.
    UpToDate {
        pub_date: OffsetDateTime,
    },
    /// A verified, newer release. Its decision is `Available`.
    Available(Arc<Checked>),
    Failed(Arc<UpdateError>),
}

/// The updater's app-wide state.
pub(crate) struct AppUpdates {
    pub(super) state:        UpdateState,
    /// `None` if the built-in keys couldn't be read: nothing is checked.
    pub(super) checker:      Option<Arc<dyn Checker>>,
    pub(super) running:      Version,
    /// What started the last check, so its result is shown or kept quiet.
    pub(super) last_trigger: Trigger,
    /// How this copy was installed, read once at startup.
    pub(super) install:      InstallMethod,
}

impl Global for AppUpdates {}

impl AppUpdates {
    pub(super) fn new(running: Version, checker: Option<Arc<dyn Checker>>) -> Self {
        Self { state: UpdateState::Idle,
               checker,
               running,
               last_trigger: Trigger::Scheduled,
               install: InstallMethod::ReleasePage }
    }

    pub(crate) fn state(&self) -> &UpdateState {
        &self.state
    }

    pub(crate) fn install_method(&self) -> InstallMethod {
        self.install
    }

    /// Whether the last check was one the user asked for, so its result is
    /// shown however it came out.
    pub(crate) fn last_check_was_requested(&self) -> bool {
        self.last_trigger == Trigger::User
    }

    pub(crate) fn running(&self) -> &Version {
        &self.running
    }

    /// Whether a check is in progress, so Check for Updates… and Check Now
    /// are disabled.
    pub(crate) fn busy(&self) -> bool {
        matches!(self.state, UpdateState::Checking)
    }
}

#[cfg(test)]
impl AppUpdates {
    /// An updater in `state`, for other modules' tests of what it shows.
    pub(crate) fn for_test(running: Version, state: UpdateState, install: InstallMethod,
                           requested: bool)
                           -> Self {
        Self { state,
               checker: None,
               running,
               last_trigger: if requested {
                   Trigger::User
               }
               else {
                   Trigger::Scheduled
               },
               install }
    }
}
