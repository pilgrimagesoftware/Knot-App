//! The staging folder beside the running bundle (D6 steps 1 and 2).
//!
//! It sits in the bundle's own folder so the final `rename(2)` stays on one
//! volume and is atomic. It's created fresh with mode 0700, and anything
//! already at its path, a symlink included, is refused: another local user
//! or process could have planted it to be written into or followed.

use std::ffi::{OsStr, OsString};
use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use semver::Version;

use crate::consts::{STAGED_ARCHIVE, STAGING_INFIX};
use crate::error::{Result, UpdateError};

/// A staging folder this process created. Removed on drop unless handed to
/// the replace helper with [`Staging::keep`], so a failed or abandoned
/// install leaves nothing behind to refuse next time.
#[derive(Debug)]
pub struct Staging {
    dir:    PathBuf,
    bundle: OsString,
    keep:   bool,
}

impl Staging {
    /// Checks Knot can write beside `bundle` and creates the staging folder
    /// for `version` there.
    ///
    /// # Errors
    ///
    /// [`UpdateError::NotWritable`] if the bundle's folder, or the bundle,
    /// isn't writable; [`UpdateError::StagingExists`] if anything is already
    /// at the staging path.
    pub fn create(bundle: &Path, version: &Version) -> Result<Self> {
        let (parent, name) = split(bundle)?;
        for path in [parent, bundle] {
            if !writable(path) {
                return Err(UpdateError::NotWritable { path: path.to_owned(), });
            }
        }
        let dir = parent.join(staging_name(name, version));
        match DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => Ok(Self { dir,
                                bundle: name.to_owned(),
                                keep: false }),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                Err(UpdateError::StagingExists { path: dir })
            }
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                Err(UpdateError::NotWritable { path: parent.to_owned(), })
            }
            Err(error) => Err(error.into()),
        }
    }

    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where the downloaded archive goes.
    #[must_use]
    pub fn archive(&self) -> PathBuf {
        self.dir.join(STAGED_ARCHIVE)
    }

    /// Where the unpacked bundle ends up: the running bundle's name, inside
    /// the staging folder.
    #[must_use]
    pub fn bundle(&self) -> PathBuf {
        self.dir.join(&self.bundle)
    }

    /// Hands the folder to the replace helper: it's no longer removed on
    /// drop.
    #[must_use]
    pub fn keep(mut self) -> PathBuf {
        self.keep = true;
        std::mem::take(&mut self.dir)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if !self.keep {
            // Best effort: a leftover is refused next time, which reports
            // itself, so there's nothing better to do with this error.
            drop(std::fs::remove_dir_all(&self.dir));
        }
    }
}

/// Removes staging folders this user's Knot left beside `bundle`: an
/// update staged and never installed, or a crash mid-download. Folders
/// owned by anyone else stay, and are refused if they're ever in the way.
/// Links are removed, never followed. Returns how many were removed.
///
/// # Errors
///
/// If the bundle's folder can't be read.
pub fn remove_leftovers(bundle: &Path) -> Result<usize> {
    use std::os::unix::fs::MetadataExt;
    let (parent, name) = split(bundle)?;
    let mut prefix = OsString::from(".");
    prefix.push(name);
    prefix.push(STAGING_INFIX);
    let prefix = prefix.to_string_lossy().into_owned();
    // SAFETY: `geteuid` takes no arguments and cannot fail.
    let uid = unsafe { libc::geteuid() };
    let mut removed = 0;
    for entry in std::fs::read_dir(parent)?.flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(&prefix)
                   && entry.metadata().is_ok_and(|meta| meta.uid() == uid);
        let Ok(kind) = entry.file_type()
        else {
            continue;
        };
        let gone = match (ours, kind.is_dir()) {
            (false, _) => continue,
            (true, true) => std::fs::remove_dir_all(entry.path()),
            (true, false) => std::fs::remove_file(entry.path()),
        };
        removed += usize::from(gone.is_ok());
    }
    Ok(removed)
}

/// `.Knot.app.update-1.47.0` for `Knot.app` and 1.47.0.
#[must_use]
pub fn staging_name(bundle: &OsStr, version: &Version) -> OsString {
    let mut name = OsString::from(".");
    name.push(bundle);
    name.push(STAGING_INFIX);
    name.push(version.to_string());
    name
}

/// The bundle's folder and file name.
pub(super) fn split(bundle: &Path) -> Result<(&Path, &OsStr)> {
    match (bundle.parent(), bundle.file_name()) {
        (Some(parent), Some(name)) if !parent.as_os_str().is_empty() => Ok((parent, name)),
        _ => Err(UpdateError::NotWritable { path: bundle.to_owned(), }),
    }
}

/// Whether this user may write to `path`, by the kernel's own rules (ACLs,
/// read-only volumes) rather than by reading mode bits.
fn writable(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes())
    else {
        return false;
    };
    // SAFETY: `path` is a NUL-terminated string that outlives the call, and
    // `access` only reads it.
    unsafe { libc::access(path.as_ptr(), libc::W_OK) == 0 }
}

#[cfg(test)]
mod tests;
