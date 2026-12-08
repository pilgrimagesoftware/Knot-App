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
//! Contract: `openspec/specs/git-operations/spec.md`, "Repository trust".

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use super::detect::{GitDirs, Stamp, resolve_dirs, stamp_of};
use crate::error::Result;

/// One folder's resolution and what it was resolved from.
struct Resolved {
    dirs:   GitDirs,
    stamps: Vec<(PathBuf, Stamp)>,
}

impl Resolved {
    fn is_current(&self) -> bool {
        self.stamps
            .iter()
            .all(|(path, stamp)| stamp_of(path) == *stamp)
    }
}

/// A std lock, as this crate depends on nothing else; its guard never spans
/// a git call, and a poisoned map is only stale answers that are checked
/// before use.
static RESOLVED: Mutex<BTreeMap<PathBuf, Resolved>> = Mutex::new(BTreeMap::new());

/// [`resolve_dirs`], answered from the last resolution of `folder` while
/// nothing it was resolved from has changed.
pub(super) fn current_dirs(folder: &Path) -> Result<Option<GitDirs>> {
    let cached = RESOLVED.lock()
                         .unwrap_or_else(PoisonError::into_inner)
                         .get(folder)
                         .filter(|resolved| resolved.is_current())
                         .map(|resolved| resolved.dirs.clone());
    if cached.is_some() {
        return Ok(cached);
    }
    // The walk is stamped before git runs: a change in between makes the
    // next call resolve again, never trust an answer read from older files.
    let walk = stamped(walked_paths(folder));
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
                    Resolved { dirs: dirs.clone(),
                               stamps });
    Ok(Some(dirs))
}

/// The `.git` git looks for from `folder` upward: in `folder` and each folder
/// above it, ending at the first that exists (or at the root).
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

fn stamped(paths: Vec<PathBuf>) -> Vec<(PathBuf, Stamp)> {
    paths.into_iter()
         .map(|path| {
             let stamp = stamp_of(&path);
             (path, stamp)
         })
         .collect()
}

#[cfg(test)]
mod tests;
