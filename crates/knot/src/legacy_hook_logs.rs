//! Removes the hook log folder older builds wrote to (`/tmp/skwad-hooks`),
//! once per launch. The hook scripts now log only when asked to, somewhere
//! else (`plugin/*/scripts/log.sh`), so nothing writes there any more and
//! what is left is stale.
//!
//! Only what is unmistakably the user's own is touched: the folder must be a
//! real folder - not a link - owned by the user, and only regular `*.log`
//! files in it that the user owns are removed, without following links. The
//! folder goes too if that leaves it empty. Anything else is left alone.
//!
//! Best-effort and quiet: runs on a thread of its own at startup, and a
//! failure is no reason to tell anyone.

use std::path::Path;

use crate::consts::LEGACY_HOOK_LOG_DIR;

/// Starts the cleanup on a background thread, off the UI thread.
pub(crate) fn remove_in_background() {
    let spawned = std::thread::Builder::new().name("legacy-hook-logs".into())
                                             .spawn(|| {
                                                 remove_legacy_logs(Path::new(LEGACY_HOOK_LOG_DIR));
                                             });
    if let Err(error) = spawned {
        eprintln!("could not start the legacy hook log cleanup: {error}");
    }
}

/// Removes the user's own `*.log` files from `folder`, then `folder` if that
/// left it empty. Returns how many files went. Does nothing unless `folder`
/// is a real folder owned by the current user.
#[cfg(unix)]
pub(crate) fn remove_legacy_logs(folder: &Path) -> usize {
    use std::os::unix::fs::MetadataExt;

    // SAFETY: `geteuid` takes no arguments, cannot fail and has no side
    // effects; it only reads the calling process's effective user id.
    let user = unsafe { libc::geteuid() };
    let owned_by_user = |metadata: &std::fs::Metadata| metadata.uid() == user;

    // `symlink_metadata`: a link in the folder's place is not followed.
    let Ok(metadata) = std::fs::symlink_metadata(folder)
    else {
        return 0;
    };
    if !metadata.is_dir() || !owned_by_user(&metadata) {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(folder)
    else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let is_log = path.extension().is_some_and(|extension| extension == "log");
        // `DirEntry::metadata` does not follow links either.
        let Ok(metadata) = entry.metadata()
        else {
            continue;
        };
        if is_log
           && metadata.file_type().is_file()
           && owned_by_user(&metadata)
           && std::fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    // Fails, and is left, while anything else is still in it.
    let _ = std::fs::remove_dir(folder);
    removed
}

/// Nothing to clean elsewhere: the folder was only ever written on Unix.
#[cfg(not(unix))]
pub(crate) fn remove_legacy_logs(_folder: &Path) -> usize {
    0
}

#[cfg(all(test, unix))]
mod tests;
