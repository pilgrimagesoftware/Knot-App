//! Unpacks the app archive into the staging folder (D6 step 3).
//!
//! Every entry is checked before anything is written, and one bad entry
//! fails the whole archive rather than being skipped: a release archive
//! has no reason to contain any of them, so one means it's damaged or
//! hostile. `tar`'s own `unpack_in` adds a second check that nothing is
//! written outside the staging folder.

use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use tar::EntryType;

use crate::consts::MAX_UNPACKED_BYTES;
use crate::error::{Result, UpdateError};

/// Group and world write permission, cleared on every unpacked entry.
const WRITE_BY_OTHERS: u32 = 0o022;

/// Unpacks `archive` into `dest` and returns the bundle's path there.
///
/// Every entry must sit under `bundle` (`Knot.app/...`) and be a file,
/// folder or symlink, and none may sit below a symlink. A symlink must point
/// inside the bundle, with any `..` at the start of its target. Archives
/// expanding past [`MAX_UNPACKED_BYTES`] are refused. No entry is left
/// writable by group or others.
///
/// # Errors
///
/// [`UpdateError::BadArchive`] for a refused entry, an oversized archive, or
/// one with no bundle; [`UpdateError::Io`] for a read or write failure.
pub fn unpack(archive: &Path, dest: &Path, bundle: &OsStr) -> Result<PathBuf> {
    unpack_from(File::open(archive)?, dest, bundle)
}

/// [`unpack`], reading the tar.gz from `archive`.
///
/// # Errors
///
/// As [`unpack`].
pub fn unpack_from(archive: impl Read, dest: &Path, bundle: &OsStr) -> Result<PathBuf> {
    let mut tar = tar::Archive::new(GzDecoder::new(archive));
    tar.set_overwrite(false);
    tar.set_preserve_permissions(false);
    tar.set_unpack_xattrs(false);
    let mut total: u64 = 0;
    for entry in tar.entries().map_err(bad)? {
        let mut entry = entry.map_err(bad)?;
        let path = entry.path().map_err(bad)?.into_owned();
        check_path(&path, bundle)?;
        check_parents(&path, dest)?;
        match entry.header().entry_type() {
            EntryType::Regular | EntryType::Directory => {}
            EntryType::Symlink => {
                let target = entry.link_name()
                                  .map_err(bad)?
                                  .ok_or_else(|| refused(&path, "a symlink with no target"))?;
                check_link(&path, &target)?;
            }
            _ => return Err(refused(&path, "not a file, folder or symlink")),
        }
        // Not the header's size: a PAX `size` record overrides that one, and
        // it's the overriding size that gets written.
        total = total.saturating_add(entry.size());
        if total > MAX_UNPACKED_BYTES {
            return Err(UpdateError::BadArchive(format!("it unpacks to more than \
                                                        {MAX_UNPACKED_BYTES} bytes")));
        }
        // Group and world write bits are dropped: once swapped in, the
        // bundle must be writable only by its owner, whatever the archive
        // says (the staging folder's 0700 only covers it until then).
        entry.set_mask(WRITE_BY_OTHERS);
        if !entry.unpack_in(dest).map_err(bad)? {
            return Err(refused(&path, "it would land outside the staging folder"));
        }
    }
    let unpacked = dest.join(bundle);
    if !std::fs::symlink_metadata(&unpacked).is_ok_and(|meta| meta.is_dir()) {
        return Err(UpdateError::BadArchive(format!("it has no {}", bundle.display())));
    }
    Ok(unpacked)
}

/// Relative, no `..`, and under `bundle/`.
fn check_path(path: &Path, bundle: &OsStr) -> Result<()> {
    let mut components = path.components();
    if components.next() != Some(Component::Normal(bundle)) {
        return Err(refused(path, "outside the app bundle"));
    }
    if components.any(|component| !matches!(component, Component::Normal(_))) {
        return Err(refused(path, "an absolute path or `..`"));
    }
    Ok(())
}

/// No folder above `path` is a symlink already unpacked into `dest`.
///
/// `unpack_in` allows an entry below a link that stays in the staging folder,
/// but [`check_link`] counts depth from the entry's path, so that path has to
/// be where the entry really lands. Asking the filesystem, rather than
/// remembering link names, also catches a name that differs only in case on a
/// case-insensitive volume.
fn check_parents(path: &Path, dest: &Path) -> Result<()> {
    if path.ancestors()
           .skip(1)
           .filter(|parent| !parent.as_os_str().is_empty())
           .any(|parent| dest.join(parent).is_symlink())
    {
        return Err(refused(path, "below a symlink"));
    }
    Ok(())
}

/// A relative target that, resolved from the link's folder, stays inside the
/// bundle.
///
/// `..` is allowed only at the start of the target. After a name it would be
/// resolved from wherever that name leads, and the name may be a link, before
/// or after this one in the archive. With the leading `..`s counted from a
/// real folder (see [`check_parents`]) and only names after them, a target can
/// leave the bundle only through another link that does, and none can.
fn check_link(link: &Path, target: &Path) -> Result<()> {
    // Depth below the bundle of the folder holding the link: `Knot.app/a/l`
    // is at depth 1 (`a`).
    let mut depth = link.components().count().saturating_sub(2);
    let mut named = false;
    for component in target.components() {
        match component {
            Component::Normal(_) => named = true,
            Component::CurDir => {}
            Component::ParentDir if named => {
                return Err(refused(link, "a symlink with `..` after a name in its target"));
            }
            Component::ParentDir if depth > 0 => depth -= 1,
            _ => return Err(refused(link, "a symlink pointing outside the app bundle")),
        }
    }
    Ok(())
}

fn refused(path: &Path, why: &str) -> UpdateError {
    UpdateError::BadArchive(format!("{}: {why}", path.display()))
}

#[expect(clippy::needless_pass_by_value, reason = "used as `map_err(bad)`")]
fn bad(error: std::io::Error) -> UpdateError {
    UpdateError::BadArchive(error.to_string())
}

#[cfg(test)]
mod tests;
