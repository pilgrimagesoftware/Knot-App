//! The replace helper (D6 step 6): the old binary, started detached as Knot
//! quits, swaps the staged bundle into place.
//!
//! Any local process can start it, and verification may be hours old, so
//! it trusts nothing it's given. The staging folder must be a real folder
//! (not a symlink) named `.<bundle>.update-*` directly beside the running
//! bundle, owned by this user and closed to everyone else. Inside it, only
//! the signed record counts ([`super::signed`]): the manifest's signature
//! is verified again against the built-in keys, its version must be the one
//! asked for, and the archive is unpacked afresh, hashed against it, into a
//! folder the helper creates. A bundle already sitting in the folder is
//! never installed. The identifier, version and code-signature checks then
//! run on what was unpacked, after Knot has exited, right before the swap.
//! Every refusal leaves both bundles untouched.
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

use super::{Expected, check, signed, staging};
use crate::consts::{
    FINISH_POLL, FINISH_UPDATE_ARG, FINISH_WAIT, PREVIOUS_SUFFIX, STAGING_INFIX, VERSION_ARG,
    WAIT_PID_ARG,
};
use crate::error::{Result, UpdateError};
use crate::keys::TrustedKeys;
use crate::manifest::Artifact;
use crate::platform;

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

/// Replaces `running` (version `running_version`) with the release signed
/// for `args.version`, whose archive is staged in `args.staging`, once
/// process `args.wait_pid` has exited.
///
/// Doesn't start the new copy: the caller opens `running` whatever the
/// outcome, which is the new version on success and the old one otherwise.
///
/// # Errors
///
/// [`UpdateError::BadStaging`] for an untrusted staging folder, or one
/// with no signed manifest or archive; [`UpdateError::BadSignature`] or
/// [`UpdateError::UnknownKey`] if the manifest isn't signed by a built-in
/// key; [`UpdateError::SizeMismatch`] or [`UpdateError::DigestMismatch`] if
/// the archive isn't the signed one; [`UpdateError::BundleMismatch`] or
/// [`UpdateError::CodeSignature`] if the unpacked bundle doesn't pass;
/// [`UpdateError::StillRunning`] if Knot didn't exit in time;
/// [`UpdateError::Io`] if the swap or a rename failed (after rolling back),
/// [`UpdateError::RollbackFailed`] if the rollback failed too.
pub fn finish(args: &FinishArgs, running: &Path, running_version: &Version) -> Result<()> {
    let keys = TrustedKeys::builtin()?;
    let wait = Wait { limit: FINISH_WAIT,
                      poll:  FINISH_POLL, };
    let moves = Moves { swap:   &mut swap,
                        rename: &mut |from, to| std::fs::rename(from, to), };
    let signed = |staging: &Path, version: &Version| {
        signed::artifact(staging, &keys, version, platform::current())
    };
    finish_with(args,
                Running { bundle:  running,
                          version: running_version, },
                &signed,
                wait,
                moves)
}

/// The copy being replaced.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Running<'a> {
    pub(crate) bundle:  &'a Path,
    pub(crate) version: &'a Version,
}

/// Reads the artifact the staging folder's signed manifest promises for a
/// version ([`signed::artifact`] with the built-in keys); tests substitute
/// their own record.
pub(crate) type SignedArtifact<'a> = &'a dyn Fn(&Path, &Version) -> Result<Artifact>;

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

pub(crate) fn finish_with(args: &FinishArgs, running: Running<'_>, signed: SignedArtifact<'_>,
                          wait: Wait, moves: Moves<'_>)
                          -> Result<()> {
    let (parent, name) = staging::split(running.bundle)?;
    let staging = trusted_staging(&args.staging, parent, name)?;
    if args.version <= *running.version {
        return Err(UpdateError::BundleMismatch(format!("{} is not newer than {}",
                                                       args.version, running.version)));
    }
    let artifact = signed(&staging, &args.version)?;
    wait_for_exit(args.wait_pid, wait)?;
    let staged = signed::unpack_verified(&staging, name, &artifact)?;
    check(&staged,
          &Expected::for_update(running.bundle, args.version.clone())?)?;

    let mut previous = OsString::from(".");
    previous.push(name);
    previous.push(PREVIOUS_SUFFIX);
    let previous = parent.join(previous);
    remove_leftover(&previous)?;
    match (moves.swap)(&staged, running.bundle) {
        // The old bundle is now inside the staging folder, removed below.
        Ok(()) => {}
        Err(error) if error.raw_os_error() == Some(libc::ENOTSUP) => {
            let rename = moves.rename;
            rename(running.bundle, &previous)?;
            if let Err(error) = rename(&staged, running.bundle) {
                return Err(match rename(&previous, running.bundle) {
                    Ok(()) => error.into(),
                    Err(rollback) => UpdateError::RollbackFailed { error,
                                                                   rollback,
                                                                   previous,
                                                                   running: running.bundle
                                                                                   .to_owned() },
                });
            }
        }
        Err(error) => return Err(error.into()),
    }
    // Best effort: the new copy is in place either way, and a leftover is
    // removed by the next update.
    drop(std::fs::remove_dir_all(&previous));
    drop(std::fs::remove_dir_all(&staging));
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

/// `staging`'s canonical path, if it's a folder this user's Knot made
/// beside `parent`. Everything after this works on that path, never on the
/// argument, so a link swapped in later isn't followed.
fn trusted_staging(staging: &Path, parent: &Path, name: &std::ffi::OsStr) -> Result<PathBuf> {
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
    Ok(canonical)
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
