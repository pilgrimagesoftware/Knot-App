//! Installing in place (macOS, not Homebrew; design D6).
//!
//! Install downloads and verifies the offer beside the running bundle
//! ([`prepare_install`]). Install and Restart then quits through the quit
//! warning, and only once the quit is certain starts the replace helper
//! ([`install_and_restart`]). The helper is this same binary, run with
//! `--finish-update` before any UI starts ([`run_helper_if_asked`]). It
//! leaves a report that the next launch reads ([`report_last_update`]).

use std::sync::Arc;

use gpui_kit::App;

use super::check::set_state;
use super::install_method::InstallMethod;
use super::log;
use super::state::{AppUpdates, Installer, UpdateState};

/// Install: download and verify the offer, off the main thread.
pub(crate) fn prepare_install(cx: &mut App) {
    let Some(updates) = cx.try_global::<AppUpdates>()
    else {
        return;
    };
    let (UpdateState::Available(checked), Some(installer)) =
        (updates.state.clone(), updates.installer.clone())
    else {
        return;
    };
    let version = checked.manifest.version.clone();
    log::line(format_args!("downloading {version} to install"));
    set_state(cx, UpdateState::Preparing(checked.clone()));
    let artifact = checked.artifact.clone();
    let task = cx.background_executor()
                 .spawn(async move { installer.prepare(&artifact, &version) });
    cx.spawn(async move |cx| {
          let prepared = task.await;
          cx.update(|cx| {
                let state = match prepared {
                    Ok(staged) => {
                        log::line(format_args!("{} is staged at {}",
                                               staged.version,
                                               staged.staging.display()));
                        UpdateState::Ready { checked, staged }
                    }
                    Err(error) => {
                        log::line(format_args!("the install failed: {error}"));
                        UpdateState::InstallFailed(error.to_string())
                    }
                };
                set_state(cx, state);
            });
      })
      .detach();
}

/// Install and Restart: quit through the normal path, and start the
/// replace helper only once the quit goes ahead. Cancelling the quit
/// warning leaves the staged update and the running copy as they were.
pub(crate) fn install_and_restart(cx: &mut App) {
    let Some(updates) = cx.try_global::<AppUpdates>()
    else {
        return;
    };
    let (UpdateState::Ready { staged, .. }, Some(installer)) =
        (updates.state.clone(), updates.installer.clone())
    else {
        return;
    };
    crate::quit_guard::request_quit_then(cx,
                                         Some(Box::new(move |cx| {
                                                  match installer.launch_helper(&staged) {
                                                      Ok(()) => {
                                                          log::line(format_args!("restarting into {}",
                                                                                 staged.version));
                                                          true
                                                      }
                                                      Err(error) => {
                                                          log::line(format_args!("the replace helper didn't start: {error}"));
                                                          set_state(cx,
                                                               UpdateState::InstallFailed(error.to_string()));
                                                          false
                                                      }
                                                  }
                                              })));
}

/// Reads what the replace helper did at the last restart: logs it, and
/// shows a failure.
pub(super) fn report_last_update(cx: &mut App) {
    let Some(data_dir) = knot_core::app_data_dir()
    else {
        return;
    };
    let Some(report) = knot_update::install::Report::take(&data_dir)
    else {
        return;
    };
    match report.error {
        None => log::line(format_args!("updated to {}", report.version)),
        Some(reason) => {
            log::line(format_args!("the update to {} didn't install: {reason}", report.version));
            set_state(cx, UpdateState::InstallFailed(reason));
            crate::update_window::open(cx);
        }
    }
}

/// The installer for this copy, if it can replace itself: macOS, in place,
/// running from a bundle.
pub(super) fn installer(install: InstallMethod, running: &knot_update::Version)
                        -> Option<Arc<dyn Installer>> {
    if install != InstallMethod::InPlace {
        return None;
    }
    platform::installer(running)
}

/// Runs the replace helper and returns `true` if this process was started
/// as one; `main` then exits without starting the UI.
pub(crate) fn run_helper_if_asked() -> bool {
    platform::run_helper_if_asked()
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

#[cfg(not(target_os = "macos"))]
mod platform {
    //! Linux and Windows only announce updates (D8).

    use std::sync::Arc;

    use super::Installer;

    pub(super) fn installer(_: &knot_update::Version) -> Option<Arc<dyn Installer>> {
        None
    }

    pub(super) fn run_helper_if_asked() -> bool {
        false
    }
}
