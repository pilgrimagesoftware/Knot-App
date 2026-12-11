//! The real installer, and the replace helper's entry point.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use gpui_kit::App;
use knot_update::install::{FinishArgs, Report, finish, prepare, remove_leftovers};
use knot_update::{Artifact, HttpTransport, UpdateError, Version};

use super::super::check::set_state;
use super::super::install_method::running_bundle;
use super::super::log;
use super::super::state::{Installer, Staged, UpdateState};

/// Prepares through [`prepare`] and starts this binary as the helper.
struct BundleInstaller {
    transport:  HttpTransport,
    bundle:     PathBuf,
    executable: PathBuf,
}

impl Installer for BundleInstaller {
    fn prepare(&self, artifact: &Artifact, version: &Version) -> knot_update::Result<Staged> {
        let prepared = prepare(&self.transport, artifact, &self.bundle, version)?;
        Ok(Staged { staging: prepared.staging,
                    version: prepared.version, })
    }

    fn launch_helper(&self, staged: &Staged) -> std::io::Result<()> {
        let wait_pid = i32::try_from(std::process::id()).map_err(std::io::Error::other)?;
        let args = FinishArgs { staging: staged.staging.clone(),
                                wait_pid,
                                version: staged.version.clone() };
        // Detached, in its own process group, and silent: Knot's stderr is
        // a pipe to its log writer, which exits with Knot. The helper's
        // outcome goes to its report instead.
        let helper = Command::new(&self.executable).args(args.to_args())
                                                   .stdin(Stdio::null())
                                                   .stdout(Stdio::null())
                                                   .stderr(Stdio::null())
                                                   .process_group(0)
                                                   .spawn()?;
        // Not waited for: it outlives Knot by design, and is reparented to
        // launchd when Knot exits.
        drop(helper);
        Ok(())
    }
}

pub(super) fn installer(running: &Version) -> Option<Arc<dyn Installer>> {
    let executable = std::env::current_exe().ok()?;
    let bundle = running_bundle(&executable)?;
    // Updates staged and never installed. Cheap, but a directory read:
    // done here, at startup, not on the render path.
    match remove_leftovers(&bundle) {
        Ok(0) => {}
        Ok(count) => log::line(format_args!("removed {count} abandoned staging folder(s)")),
        Err(error) => log::line(format_args!("couldn't look for abandoned updates: {error}")),
    }
    Some(Arc::new(BundleInstaller { transport: HttpTransport::download(running),
                                    bundle,
                                    executable }))
}

pub(super) fn run_helper_if_asked() -> bool {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(parsed) = FinishArgs::parse(&args)
    else {
        return false;
    };
    // A malformed helper command line is no one's update to report.
    let Ok(args) = parsed
    else {
        return true;
    };
    let bundle = std::env::current_exe().ok()
                                        .and_then(|exe| running_bundle(&exe));
    let outcome = match &bundle {
        Some(bundle) => run(&args, bundle),
        None => Err(UpdateError::BadStaging { path:   args.staging.clone(),
                                              reason: "the helper isn't running from a bundle", }),
    };
    let report = Report { version: args.version.to_string(),
                          error:   outcome.err().map(|error| error.to_string()), };
    if let Some(data_dir) = knot_core::app_data_dir() {
        // Nothing to tell if this fails: there's no UI and no log here.
        drop(report.write(&data_dir));
    }
    // Whichever version is in place now: the new one, or the old one after
    // a refusal or rollback. Either way the user asked for Knot to reopen.
    if let Some(bundle) = bundle {
        drop(Command::new("/usr/bin/open").arg(bundle).status());
    }
    true
}

fn run(args: &FinishArgs, bundle: &Path) -> knot_update::Result<()> {
    let running = Version::parse(crate::about_window::build_info::version())
        .map_err(|error| UpdateError::Malformed(error.to_string()))?;
    finish(args, bundle, &running)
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
