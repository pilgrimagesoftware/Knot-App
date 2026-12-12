//! Knot's own updates (#9): the release feed is checked shortly after launch
//! and then once a day, or when the user asks; a newly found version is
//! announced once; and every result goes to the application log.
//!
//! Contract: `openspec/changes/in-app-updater` (`app-updates`), design D10.
//!
//! The feed, its signature and the version decision are `knot-update`'s.
//! This module owns when a check runs and what the app does with its
//! result. A check blocks on the network, so it runs on the background
//! executor; its result is recorded on the main thread, into the
//! [`AppUpdates`] global, which windows observe to repaint.
//!
//! On macOS a copy not installed by Homebrew can also replace itself
//! (design D6); `replace` drives that, over `knot_update::install`.

mod announce;
mod check;
mod install_method;
mod log;
mod replace;
mod state;

#[cfg(test)]
pub(crate) use check::start_checking_for_test;
pub(crate) use check::{Trigger, check_now, install, skip_version};
pub(crate) use install_method::InstallMethod;
pub(crate) use log::line as log_line;
pub(crate) use replace::{install_and_restart, prepare_install, run_helper_if_asked};
#[cfg(test)]
pub(crate) use state::Staged;
pub(crate) use state::{AppUpdates, UpdateState};

#[cfg(test)]
mod tests;
