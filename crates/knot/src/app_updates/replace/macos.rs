//! The real installer, and the replace helper's entry point.

use std::ffi::OsString;
use std::fs::OpenOptions;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use gpui_kit::App;
use knot_update::install::{FinishArgs, Report, finish, prepare, remove_leftovers};
use knot_update::{Checked, HttpTransport, UpdateError, Version};

use super::super::install_method::running_bundle;
use super::super::log;
use super::super::state::{Installer, Staged};
use crate::consts::UPDATE_HELPER_LOG_FILE_NAME;

/// Prepares through [`prepare`] and starts this binary as the helper.
struct BundleInstaller {
    transport:  HttpTransport,
    bundle:     PathBuf,
    executable: PathBuf,
}

impl Installer for BundleInstaller {
    fn prepare(&self, checked: &Checked) -> knot_update::Result<Staged> {
        let prepared = prepare(&self.transport, checked, &self.bundle)?;
        Ok(Staged { staging: prepared.staging,
                    version: prepared.version, })
    }

    fn launch_helper(&self, staged: &Staged) -> std::io::Result<()> {
        let wait_pid = i32::try_from(std::process::id()).map_err(std::io::Error::other)?;
        let args = FinishArgs { staging: staged.staging.clone(),
                                wait_pid,
                                version: staged.version.clone() };
        // Detached, in its own process group. Not on Knot's stderr: that's
        // a pipe to its log writer, which exits with Knot. The helper's
        // outcome goes to its report; its own log only says when that
        // couldn't be written.
        let helper = Command::new(&self.executable).args(args.to_args())
                                                   .stdin(Stdio::null())
                                                   .stdout(Stdio::null())
                                                   .stderr(helper_log())
                                                   .process_group(0)
                                                   .spawn()?;
        // Not waited for: it outlives Knot by design, and is reparented to
        // launchd when Knot exits.
        drop(helper);
        Ok(())
    }
}

/// The replace helper's stderr: appended to [`UPDATE_HELPER_LOG_FILE_NAME`]
/// in the log folder, or discarded if that can't be opened.
fn helper_log() -> Stdio {
    knot_core::log_dir().and_then(|directory| {
                            std::fs::create_dir_all(&directory).ok()?;
                            OpenOptions::new().create(true)
                                              .append(true)
                                              .open(directory.join(UPDATE_HELPER_LOG_FILE_NAME))
                                              .ok()
                        })
                        .map_or_else(Stdio::null, Stdio::from)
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
    let report = Report { version: args.version.clone(),
                          error:   outcome.err().map(|error| error.to_string()), };
    // Reopen whatever happens here: a lost report is shown as an unfinished
    // update at the next launch, and this line says why.
    match knot_core::app_data_dir() {
        Some(data_dir) => {
            if let Err(error) = report.write(&data_dir) {
                log::line(format_args!("couldn't write the update report to {}: {error}",
                                       data_dir.display()));
            }
        }
        None => log::line("no data folder for the update report"),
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
    let Some(taken) = Report::take(&data_dir)
    else {
        return;
    };
    super::show_last_update(cx, taken);
}
