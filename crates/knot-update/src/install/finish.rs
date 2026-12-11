//! The replace helper (D6 step 6): the old binary, started detached as Knot
//! quits, swaps the staged bundle into place.
//!
//! Any local process can start it, and verification may be hours old, so
//! it trusts nothing it's given. The staging folder must be a real folder
//! (not a symlink) named `.<bundle>.update-*` directly beside the running
//! bundle, owned by this user and closed to everyone else. The identifier,
//! version and signature checks run again after Knot has exited, right
//! before the swap. Every refusal leaves both bundles untouched.
//!
//! The swap is one `renamex_np(RENAME_SWAP)`, so there's no moment with no
//! `Knot.app`. On a volume without swap support (not APFS) it falls back to
//! two renames, rolling the first back if the second fails.

use std::ffi::{CString, OsString};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use semver::Version;

use super::{Expected, check, staging};
use crate::consts::{
    FINISH_POLL, FINISH_UPDATE_ARG, FINISH_WAIT, PREVIOUS_SUFFIX, STAGING_INFIX, VERSION_ARG,
    WAIT_PID_ARG,
};
use crate::error::{Result, UpdateError};

/// `--finish-update <staging> --wait-pid <pid> --version <version>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishArgs {
    pub staging:  PathBuf,
    pub wait_pid: i32,
    pub version:  Version,
}

impl FinishArgs {
    /// The helper's arguments, or `None` if `args` (program name excluded)
    /// don't start helper mode. Anything else on that command line is an
    /// error, not ignored.
    #[must_use]
    pub fn parse(args: &[OsString]) -> Option<Result<Self>> {
        let [flag, staging, pid_flag, pid, version_flag, version] = args
        else {
            return (args.first()? == FINISH_UPDATE_ARG).then(|| Err(malformed()));
        };
        if flag != FINISH_UPDATE_ARG {
            return None;
        }
        if pid_flag != WAIT_PID_ARG || version_flag != VERSION_ARG {
            return Some(Err(malformed()));
        }
        // Positive only: `kill(0, ..)` and negative ids address process groups.
        let wait_pid = pid.to_str()
                          .and_then(|pid| pid.parse::<i32>().ok())
                          .filter(|pid| *pid > 0);
        let version = version.to_str()
                             .and_then(|version| Version::parse(version).ok());
        Some(match (wait_pid, version) {
                 (Some(wait_pid), Some(version)) => Ok(Self { staging: staging.into(),
                                                              wait_pid,
                                                              version }),
                 _ => Err(malformed()),
             })
    }

    /// The command line [`FinishArgs::parse`] reads back.
    #[must_use]
    pub fn to_args(&self) -> Vec<OsString> {
        vec![FINISH_UPDATE_ARG.into(),
             self.staging.clone().into(),
             WAIT_PID_ARG.into(),
             self.wait_pid.to_string().into(),
             VERSION_ARG.into(),
             self.version.to_string().into()]
    }
}

fn malformed() -> UpdateError {
    UpdateError::Malformed(format!("usage: {FINISH_UPDATE_ARG} <staging> {WAIT_PID_ARG} <pid> \
                                    {VERSION_ARG} <version>"))
}

/// Replaces `running` (version `running_version`) with the bundle staged
/// in `args.staging`, once process `args.wait_pid` has exited.
///
/// Doesn't start the new copy: the caller opens `running` whatever the
/// outcome, which is the new version on success and the old one otherwise.
///
/// # Errors
///
/// [`UpdateError::BadStaging`] for an untrusted staging folder;
/// [`UpdateError::BundleMismatch`] or [`UpdateError::CodeSignature`] if the
/// staged bundle no longer passes; [`UpdateError::StillRunning`] if Knot
/// didn't exit in time; [`UpdateError::Io`] if the swap or a rename failed
/// (after rolling back).
pub fn finish(args: &FinishArgs, running: &Path, running_version: &Version) -> Result<()> {
    let wait = Wait { limit: FINISH_WAIT,
                      poll:  FINISH_POLL, };
    let moves = Moves { swap:   &mut swap,
                        rename: &mut |from, to| std::fs::rename(from, to), };
    finish_with(args, running, running_version, wait, moves)
}

/// How long to wait for the quitting copy, and how often to look.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Wait {
    pub(crate) limit: Duration,
    pub(crate) poll:  Duration,
}

type Move<'a> = &'a mut dyn FnMut(&Path, &Path) -> io::Result<()>;

/// The filesystem moves the swap is made of; tests substitute failing ones.
pub(crate) struct Moves<'a> {
    /// Exchanges two paths atomically ([`swap`]).
    pub(crate) swap:   Move<'a>,
    /// `rename(2)`, for the fallback.
    pub(crate) rename: Move<'a>,
}

pub(crate) fn finish_with(args: &FinishArgs, running: &Path, running_version: &Version,
                          wait: Wait, moves: Moves<'_>)
                          -> Result<()> {
    let (parent, name) = staging::split(running)?;
    let staged = trusted_bundle(&args.staging, parent, name)?;
    if args.version <= *running_version {
        return Err(UpdateError::BundleMismatch(format!("{} is not newer than {running_version}",
                                                       args.version)));
    }
    wait_for_exit(args.wait_pid, wait)?;
    check(&staged,
          &Expected::for_update(running, args.version.clone())?)?;

    let mut previous = OsString::from(".");
    previous.push(name);
    previous.push(PREVIOUS_SUFFIX);
    let previous = parent.join(previous);
    remove_leftover(&previous)?;
    match (moves.swap)(&staged, running) {
        // The old bundle is now inside the staging folder, removed below.
        Ok(()) => {}
        Err(error) if error.raw_os_error() == Some(libc::ENOTSUP) => {
            let rename = moves.rename;
            rename(running, &previous)?;
            if let Err(error) = rename(&staged, running) {
                rename(&previous, running)?;
                return Err(error.into());
            }
        }
        Err(error) => return Err(error.into()),
    }
    // Best effort: the new copy is in place either way, and a leftover is
    // removed by the next update.
    drop(std::fs::remove_dir_all(&previous));
    drop(std::fs::remove_dir_all(&args.staging));
    Ok(())
}

/// Exchanges `a` and `b` in one step: each path names what the other did.
/// Fails with `ENOTSUP` on a volume that can't swap.
fn swap(a: &Path, b: &Path) -> io::Result<()> {
    let a = CString::new(a.as_os_str().as_bytes())?;
    let b = CString::new(b.as_os_str().as_bytes())?;
    // SAFETY: both pointers are NUL-terminated strings owned by `a` and `b`,
    // which outlive the call; `renamex_np` only reads them.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } == 0 {
        Ok(())
    }
    else {
        Err(io::Error::last_os_error())
    }
}

/// The bundle inside `staging`, if `staging` is one this user's Knot made
/// beside `parent`.
fn trusted_bundle(staging: &Path, parent: &Path, name: &std::ffi::OsStr) -> Result<PathBuf> {
    let refuse = |reason| UpdateError::BadStaging { path: staging.to_owned(),
                                                    reason };
    let meta = std::fs::symlink_metadata(staging).map_err(|_| refuse("it doesn't exist"))?;
    if meta.is_symlink() || !meta.is_dir() {
        return Err(refuse("not a folder"));
    }
    if meta.uid() != effective_uid() {
        return Err(refuse("owned by another user"));
    }
    if meta.permissions().mode() & 0o077 != 0 {
        return Err(refuse("open to other users"));
    }
    let canonical = staging.canonicalize()?;
    if canonical.parent() != Some(parent.canonicalize()?.as_path()) {
        return Err(refuse("not beside the running bundle"));
    }
    let mut prefix = OsString::from(".");
    prefix.push(name);
    prefix.push(STAGING_INFIX);
    let is_staging = canonical.file_name()
                              .and_then(|file| file.to_str())
                              .zip(prefix.to_str())
                              .is_some_and(|(file, prefix)| file.starts_with(prefix));
    if !is_staging {
        return Err(refuse("not a staging folder"));
    }
    let bundle = canonical.join(name);
    if !std::fs::symlink_metadata(&bundle).is_ok_and(|meta| meta.is_dir()) {
        return Err(refuse("it holds no bundle"));
    }
    Ok(bundle)
}

/// Clears a `.Knot.app.previous` left by an interrupted update, without
/// following it if it's a link.
fn remove_leftover(path: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn wait_for_exit(pid: i32, wait: Wait) -> Result<()> {
    let start = Instant::now();
    while alive(pid) {
        if start.elapsed() >= wait.limit {
            return Err(UpdateError::StillRunning);
        }
        std::thread::sleep(wait.poll);
    }
    Ok(())
}

fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 sends nothing; `kill` only checks that `pid` exists
    // and may be signalled.
    let found = unsafe { libc::kill(pid, 0) } == 0;
    found || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

fn effective_uid() -> u32 {
    // SAFETY: `geteuid` takes no arguments and cannot fail.
    unsafe { libc::geteuid() }
}

#[cfg(test)]
mod tests;
