//! Finding the command-line tools Knot shells out to when the process's own
//! `PATH` does not name them.
//!
//! A macOS app launched from Finder inherits launchd's `PATH`, which is
//! `/usr/bin:/bin:/usr/sbin:/sbin` and nothing else. Every tool installed by
//! Homebrew, cargo, npm or pip is therefore invisible to it, while the same
//! binary is on `PATH` for every shell the user has ever opened - so the app
//! reports a tool missing on a machine that has it.
//!
//! The fix is one merged search path, used by every subsystem that spawns a
//! tool: the process's own `PATH` first, so a shell-launched app keeps the
//! user's exact ordering, then, on Unix, the standard install locations
//! from `crate::consts::EXEC_PATH_FALLBACK_DIRS`.
//!
//! Only absolute entries are kept or searched. A relative entry - `.`, a
//! bare `bin`, an unexpanded `~/...`, or on Windows a drive-root-relative
//! `\usr\local\bin` - names a different directory depending on where the
//! process happens to be, which is a place to plant a program rather than
//! an install location (security pass S1).
//!
//! Shared here rather than per crate because a tool found by one subsystem
//! and not by another is the confusing half-failure this exists to prevent:
//! `knot-agent-launch` spawns ACP adapters, `knot-forge` spawns `gh`, and
//! both mean the same thing by "installed".

use std::path::{Path, PathBuf};

/// The search path Knot spawns tools with, built from this process's
/// environment.
#[must_use]
pub fn search_path() -> String {
    search_path_for(&std::env::var("PATH").unwrap_or_default(),
                    &std::env::var("HOME").unwrap_or_default())
}

/// Pure form of [`search_path`] for tests and callers already holding the
/// values.
///
/// `process_path` entries win the ordering; on Unix the fallbacks follow,
/// with `~`-prefixed ones expanded against `home`; an entry already named is
/// not duplicated. Every entry that is not absolute is dropped - including a
/// `~` fallback when `home` is empty, which would otherwise be relative to
/// the working directory.
///
/// Split and joined with the platform's separator (#602): `:` on Unix, `;`
/// on Windows, where entries such as `C:\Program Files\nodejs` hold a `:`.
/// An entry `join_paths` cannot write back is dropped rather than losing the
/// whole path: on Unix one holding `:` (a fallback under an odd `HOME`), on
/// Windows one holding `"`. std quotes a Windows entry holding `;`, so that
/// one is kept.
#[must_use]
pub fn search_path_for(process_path: &str, home: &str) -> String {
    let mut merged: Vec<PathBuf> = Vec::new();
    for entry in std::env::split_paths(process_path).chain(fallback_dirs(home)) {
        // Compared as strings, not as paths: `PathBuf`'s equality ignores a
        // trailing `/`, and the entries are kept exactly as given.
        let named = merged.iter()
                          .any(|seen| seen.as_os_str() == entry.as_os_str());
        if !entry.is_absolute() || named || std::env::join_paths([&entry]).is_err() {
            continue;
        }
        merged.push(entry);
    }
    // Cannot fail: every entry was joined on its own above, and
    // `join_paths` judges each entry alone (`:` on Unix, `"` on Windows).
    std::env::join_paths(merged).map_or_else(|_| String::new(),
                                             |joined| joined.to_string_lossy().into_owned())
}

/// The absolute path `program` resolves to on [`search_path`], or `None`
/// when no directory on it holds an executable by that name.
///
/// Setting `PATH` on the child would in fact be enough on its own today:
/// `std` deliberately avoids `posix_spawn` when the program is a bare name
/// and `PATH` was set, falling back to `fork`/`exec` with the new
/// environment in place so `execvp` searches it. That is std's
/// implementation talking, though, not its documented contract - and the
/// underlying C function searches the *calling* process's `PATH`.
///
/// Resolving first does not rely on it, and buys something either way:
/// "not installed" becomes a decision this crate made about a list of
/// directories it can name, rather than an inference from a spawn error
/// that `NotFound` could also mean something else about.
///
/// A `program` that already contains a separator is returned unchanged -
/// it names a file, not something to look up.
#[must_use]
pub fn resolve_program(program: &str) -> Option<PathBuf> {
    resolve_program_on(&search_path(), program)
}

/// [`resolve_program`], against a supplied search path.
///
/// On Windows a bare name is tried with each `PATHEXT` extension, as the
/// shell does, so `npm` finds `npm.cmd` - and not the extensionless `npm`
/// shell script Node.js installs beside it for Git Bash (#602).
///
/// Directories that are not absolute are skipped, as [`search_path_for`]
/// drops them: a caller-supplied path gets the same guarantee.
#[must_use]
pub fn resolve_program_on(search_path: &str, program: &str) -> Option<PathBuf> {
    if program.is_empty() {
        return None;
    }
    if program.chars().any(std::path::is_separator) {
        return Some(PathBuf::from(program));
    }

    let names = candidate_names(program);
    std::env::split_paths(search_path).filter(|dir| dir.is_absolute())
                                      .find_map(|dir| {
                                          names.iter()
                                               .map(|name| dir.join(name))
                                               .find(|candidate| is_executable_file(candidate))
                                      })
}

/// The file names `program` may have on disk: itself, on Unix.
#[cfg(not(windows))]
fn candidate_names(program: &str) -> Vec<String> {
    vec![program.to_owned()]
}

/// The file names `program` may have on disk, per this process's
/// `PATHEXT`.
#[cfg(windows)]
fn candidate_names(program: &str) -> Vec<String> {
    pathext_names(program, &std::env::var("PATHEXT").unwrap_or_default())
}

/// `program` as Windows looks it up: as given when it already ends in one
/// of `pathext`'s extensions, otherwise with each of them appended, in
/// order. An empty `pathext` means [`crate::consts::DEFAULT_PATHEXT`]. Pure,
/// and compiled for Unix tests too.
#[cfg(any(windows, test))]
fn pathext_names(program: &str, pathext: &str) -> Vec<String> {
    let pathext = if pathext.trim().is_empty() {
        crate::consts::DEFAULT_PATHEXT
    }
    else {
        pathext
    };
    let extensions: Vec<String> = pathext.split(';')
                                         .map(str::trim)
                                         .filter(|extension| extension.starts_with('.'))
                                         .map(str::to_ascii_lowercase)
                                         .collect();
    let lower = program.to_ascii_lowercase();
    if extensions.iter()
                 .any(|extension| lower.ends_with(extension.as_str()))
    {
        return vec![program.to_owned()];
    }
    extensions.iter()
              .map(|extension| format!("{program}{extension}"))
              .collect()
}

/// The standard install locations, `~` expanded against `home`.
#[cfg(unix)]
fn fallback_dirs(home: &str) -> impl Iterator<Item = PathBuf> + '_ {
    crate::consts::EXEC_PATH_FALLBACK_DIRS.iter()
                                          .map(move |dir| PathBuf::from(expand_home(dir, home)))
}

/// None on Windows: see `crate::consts::EXEC_PATH_FALLBACK_DIRS`.
#[cfg(not(unix))]
fn fallback_dirs(_home: &str) -> impl Iterator<Item = PathBuf> {
    std::iter::empty()
}

/// Expands a leading `~` against `home`, leaving the entry literal (and so
/// relative, and dropped) when there is no home directory to expand against.
#[cfg(unix)]
fn expand_home(dir: &str, home: &str) -> String {
    match dir.strip_prefix('~') {
        Some(suffix) if !home.is_empty() => format!("{home}{suffix}"),
        _ => dir.to_owned(),
    }
}

/// Whether `candidate` is something that can actually be spawned.
///
/// Metadata is read through the symlink, not at it: Homebrew installs every
/// binary as a link into its Cellar, so testing the link itself would reject
/// the most common install there is.
#[cfg(unix)]
fn is_executable_file(candidate: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    std::fs::metadata(candidate).is_ok_and(|meta| {
                                    meta.is_file() && meta.permissions().mode() & 0o111 != 0
                                })
}

#[cfg(not(unix))]
fn is_executable_file(candidate: &Path) -> bool {
    std::fs::metadata(candidate).is_ok_and(|meta| meta.is_file())
}

#[cfg(test)]
mod tests;
