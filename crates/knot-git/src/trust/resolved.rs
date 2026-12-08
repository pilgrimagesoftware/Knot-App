//! Where each folder's repository keeps its configuration, remembered while
//! nothing git resolved it from has changed.
//!
//! `resolve_dirs` spawns `git rev-parse` - before #540 it ran in front of
//! every trust-checked git call, two process spawns for each. The answer is
//! kept here per folder, beside a stamp of every file git read to reach it,
//! and handed back only while all of them stand exactly as stamped:
//!
//! - the `.git` of the folder and of each folder above it, up to and including
//!   the first that exists - git walks up from the folder to that one, so a
//!   `.git` appearing in between, or the one found being rewritten or swapped,
//!   changes where the folder leads;
//! - the resolved git dir's `commondir` and `gitdir` pointer files, which a
//!   linked worktree is redirected through.
//!
//! A stamp is [`FileStamp`]: modification time and length, and on Unix the
//! inode and status-change time, so a file rewritten with its modification
//! time put back (`touch -r`) or replaced by another one reads as changed.
//! Only "this is a repository" is remembered: a folder found to be in none is
//! asked again every time, so a cached "none" can never let git run unchecked.
//!
//! The folder is canonicalised on every check, and an answer stands only for
//! the canonical path it was resolved from; the walk is over that path's
//! ancestors. A folder reached through a link is therefore resolved again
//! once the link points somewhere else, even when nothing the old answer was
//! read from changed.
//!
//! Unix only: elsewhere a file carries no inode or status-change time, so a
//! rewrite with its time put back would go unseen, and every check resolves
//! the folder afresh instead.
//!
//! Contract: `openspec/specs/git-operations/spec.md`, "Repository trust".

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::sync::{Mutex, PoisonError};

use super::detect::{GitDirs, resolve_dirs};
#[cfg(unix)]
use super::detect::{Stamp, stamp_of};
use crate::error::Result;

/// One folder's resolution: the canonical path it was resolved from, and
/// what it was resolved through.
#[cfg(unix)]
struct Resolved {
    canonical: PathBuf,
    dirs:      GitDirs,
    stamps:    Vec<(PathBuf, Stamp)>,
}

#[cfg(unix)]
impl Resolved {
    /// Whether this answer stands for a folder that now canonicalises to
    /// `canonical`.
    fn is_current(&self, canonical: &Path) -> bool {
        self.canonical == canonical
        && self.stamps
               .iter()
               .all(|(path, stamp)| stamp_of(path) == *stamp)
    }
}

/// A std lock, as this crate depends on nothing else; its guard never spans
/// a git call, and a poisoned map is only stale answers that are checked
/// before use.
#[cfg(unix)]
static RESOLVED: Mutex<std::collections::BTreeMap<PathBuf, Resolved>> =
    Mutex::new(std::collections::BTreeMap::new());

/// [`resolve_dirs`], resolved afresh on every check: without an inode and a
/// status-change time a rewritten file cannot be told from an unchanged one.
#[cfg(not(unix))]
pub(super) fn current_dirs(folder: &Path) -> Result<Option<GitDirs>> {
    resolve_dirs(folder)
}

/// [`resolve_dirs`], answered from the last resolution of `folder` while it
/// still canonicalises to the same path and nothing it was resolved from has
/// changed.
#[cfg(unix)]
pub(super) fn current_dirs(folder: &Path) -> Result<Option<GitDirs>> {
    // A folder that will not canonicalise - gone, or unreadable - is left to
    // git, uncached.
    let Ok(canonical) = std::fs::canonicalize(folder)
    else {
        return resolve_dirs(folder);
    };
    let cached = RESOLVED.lock()
                         .unwrap_or_else(PoisonError::into_inner)
                         .get(folder)
                         .filter(|resolved| resolved.is_current(&canonical))
                         .map(|resolved| resolved.dirs.clone());
    if cached.is_some() {
        return Ok(cached);
    }
    // The walk is stamped before git runs: a change in between makes the
    // next call resolve again, never trust an answer read from older files.
    let walk = stamped(walked_paths(&canonical));
    let Some(dirs) = resolve_dirs(folder)?
    else {
        RESOLVED.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(folder);
        return Ok(None);
    };
    let mut stamps = walk;
    stamps.extend(stamped(dirs.pointer_files()));
    RESOLVED.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(folder.to_path_buf(),
                    Resolved { canonical,
                               dirs: dirs.clone(),
                               stamps });
    Ok(Some(dirs))
}

/// The `.git` git looks for from `folder` upward: in `folder` and each folder
/// above it, ending at the first that exists (or at the root).
#[cfg(unix)]
fn walked_paths(folder: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for ancestor in folder.ancestors() {
        let candidate = ancestor.join(".git");
        let found = std::fs::symlink_metadata(&candidate).is_ok();
        paths.push(candidate);
        if found {
            break;
        }
    }
    paths
}

#[cfg(unix)]
fn stamped(paths: Vec<PathBuf>) -> Vec<(PathBuf, Stamp)> {
    paths.into_iter()
         .map(|path| {
             let stamp = stamp_of(&path);
             (path, stamp)
         })
         .collect()
}

#[cfg(all(test, unix))]
mod tests;
