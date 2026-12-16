//! Unit tests for [`super`].
//!
//! Search paths are built with [`joined`] and read back with [`split`], so
//! the same tests hold on Windows (`;`) and Unix (`:`). Splitting on a
//! literal `:` cut every result in the wrong place on Windows (#602).

use std::fs;

use super::{pathext_names, resolve_program_on, search_path_for};

/// `entries` joined with this platform's separator.
fn joined(entries: &[&str]) -> String {
    std::env::join_paths(entries).expect("no refused character in a test entry")
                                 .to_string_lossy()
                                 .into_owned()
}

/// `path`'s entries, split the way a spawned process would read them.
fn split(path: &str) -> Vec<String> {
    std::env::split_paths(path).map(|entry| entry.display().to_string())
                               .collect()
}

#[cfg(unix)]
#[test]
fn process_entries_come_first_and_keep_their_order() {
    let path = search_path_for(&joined(&["/usr/local/bin", "/usr/bin"]), "/Users/tester");
    let entries = split(&path);

    assert_eq!(&entries[..2],
               &["/usr/local/bin", "/usr/bin"],
               "the process's own PATH entries must keep their order and come first");
    assert!(entries.iter().any(|entry| entry == "/opt/homebrew/bin"));
    assert!(entries.iter()
                   .any(|entry| entry == "/Users/tester/.cargo/bin"));
}

#[cfg(unix)]
#[test]
fn a_fallback_already_on_the_process_path_is_not_repeated() {
    let path = search_path_for(&joined(&["/opt/homebrew/bin", "/usr/bin", "/bin"]),
                               "/Users/tester");
    let entries = split(&path);

    assert_eq!(entries.iter()
                      .filter(|entry| *entry == "/opt/homebrew/bin")
                      .count(),
               1,
               "a fallback already named by the process PATH must not be appended again");
    assert_eq!(entries[0], "/opt/homebrew/bin",
               "and it keeps the process PATH's ordering (first, in this case)");
}

#[cfg(unix)]
#[test]
fn tilde_fallbacks_expand_against_home() {
    let path = search_path_for("", "/Users/tester");
    let entries = split(&path);

    for expected in ["/Users/tester/.cargo/bin",
                     "/Users/tester/.local/bin",
                     "/Users/tester/.npm-global/bin"]
    {
        assert!(entries.iter().any(|entry| entry == expected),
                "missing {expected} in {path}");
    }
    assert!(!entries.iter().any(|entry| entry.starts_with('~')),
            "no literal `~` entry may survive into the merged path");
}

/// A literal `~/.cargo/bin` is relative to the working directory, not a
/// home directory: with no `HOME` the `~` fallbacks are dropped (S1).
#[cfg(unix)]
#[test]
fn an_empty_home_drops_the_tilde_fallbacks() {
    let entries = split(&search_path_for("", ""));

    assert!(!entries.iter().any(|entry| entry.starts_with('~')),
            "an unexpanded `~` entry must not survive: {entries:?}");
    assert!(entries.iter().any(|entry| entry == "/opt/homebrew/bin"),
            "the absolute fallbacks are unaffected");
}

/// The bug every caller of this module exists for: the `PATH` a
/// Finder-launched macOS app actually sees.
#[cfg(unix)]
#[test]
fn the_launchd_gui_path_gains_the_standard_install_locations() {
    let path = search_path_for(&joined(&["/usr/bin", "/bin", "/usr/sbin", "/sbin"]),
                               "/Users/tester");
    let entries = split(&path);

    for expected in ["/opt/homebrew/bin",
                     "/usr/local/bin",
                     "/Users/tester/.cargo/bin",
                     "/Users/tester/.local/bin",
                     "/Users/tester/.npm-global/bin"]
    {
        assert!(entries.iter().any(|entry| entry == expected),
                "missing {expected} in {path}");
    }
    assert_eq!(entries.first().map(String::as_str),
               Some("/usr/bin"),
               "the launchd entries must still come first when present");
}

#[test]
fn an_executable_resolves_to_the_first_directory_holding_it() {
    let first = tempfile::tempdir().expect("temp dir");
    let second = tempfile::tempdir().expect("temp dir");
    write_executable(first.path(), "knot-test-tool");
    write_executable(second.path(), "knot-test-tool");

    let path = format!("{}:{}", first.path().display(), second.path().display());

    assert_eq!(resolve_program_on(&path, "knot-test-tool"),
               Some(first.path().join("knot-test-tool")),
               "the earlier directory on the search path wins");
}

#[test]
fn a_directory_later_on_the_path_is_still_searched() {
    let empty = tempfile::tempdir().expect("temp dir");
    let holding = tempfile::tempdir().expect("temp dir");
    write_executable(holding.path(), "knot-test-tool");

    let path = format!("{}:{}", empty.path().display(), holding.path().display());

    assert_eq!(resolve_program_on(&path, "knot-test-tool"),
               Some(holding.path().join("knot-test-tool")));
}

#[test]
fn a_non_executable_file_does_not_resolve() {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("knot-test-tool"), b"not runnable").expect("write");

    assert_eq!(resolve_program_on(&dir.path().display().to_string(), "knot-test-tool"),
               None,
               "a readable file that cannot be run is not the tool");
}

#[test]
fn a_program_absent_from_every_directory_does_not_resolve() {
    let dir = tempfile::tempdir().expect("temp dir");

    assert_eq!(resolve_program_on(&dir.path().display().to_string(), "knot-test-tool"),
               None);
}

#[test]
fn a_program_naming_a_file_is_taken_as_given() {
    assert_eq!(resolve_program_on("/usr/bin", "/opt/custom/gh"),
               Some("/opt/custom/gh".into()),
               "a path is a path, not something to look up");
}

#[test]
fn an_empty_program_does_not_resolve() {
    assert_eq!(resolve_program_on("/usr/bin", ""), None);
}

#[cfg(unix)]
fn write_executable(dir: &std::path::Path, name: &str) {
    use std::os::unix::fs::PermissionsExt;

    let path = dir.join(name);
    fs::write(&path, b"#!/bin/sh\n").expect("write");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
}

#[cfg(not(unix))]
fn write_executable(dir: &std::path::Path, name: &str) {
    fs::write(dir.join(name), b"").expect("write");
}

/// #602 must not change Unix: entries still split on `:` only, empty ones
/// are dropped, and duplicates are matched exactly as written - a trailing
/// `/` keeps an entry distinct, as the old string compare did.
#[cfg(unix)]
#[test]
fn unix_search_paths_split_and_join_on_colons_as_before() {
    let path = search_path_for("/a b/bin::/usr/bin/:/a b/bin:/usr/bin", "");

    let entries: Vec<&str> = path.split(':').collect();
    assert_eq!(&entries[..3], &["/a b/bin", "/usr/bin/", "/usr/bin"]);
    assert_eq!(entries.iter().filter(|entry| **entry == "/a b/bin").count(),
               1);
}

#[test]
fn a_bare_windows_name_tries_each_pathext_extension_in_order() {
    assert_eq!(pathext_names("npm", ".COM;.EXE;.BAT;.CMD"),
               ["npm.com", "npm.exe", "npm.bat", "npm.cmd"]);
}

#[test]
fn a_windows_name_already_carrying_an_extension_is_taken_as_given() {
    assert_eq!(pathext_names("npm.CMD", ".EXE;.CMD"), ["npm.CMD"]);
}

#[test]
fn an_unset_pathext_falls_back_to_the_default_list() {
    assert_eq!(pathext_names("gh", ""),
               ["gh.com", "gh.exe", "gh.bat", "gh.cmd"]);
}

/// #602: `C:\Program Files\nodejs` holds a `:`; splitting on it would cut
/// every Windows entry in two.
#[cfg(windows)]
#[test]
fn windows_entries_keep_their_drive_letters() {
    let path = search_path_for(r"C:\Program Files\nodejs;C:\Windows\System32",
                               r"C:\Users\t");

    let entries: Vec<&str> = path.split(';').collect();
    assert_eq!(&entries[..2],
               &[r"C:\Program Files\nodejs", r"C:\Windows\System32"]);
}

/// #602: Node.js installs an extensionless `npm` (a Git Bash script) beside
/// `npm.cmd`; only the `.cmd` can be spawned.
#[cfg(windows)]
#[test]
fn a_bare_name_resolves_to_its_cmd_shim_on_windows() {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("npm"), b"#!/bin/sh\n").expect("write");
    fs::write(dir.path().join("npm.cmd"), b"@echo off\r\n").expect("write");
    let path =
        std::env::join_paths([r"C:\nowhere", &dir.path().display().to_string()]).expect("join")
                                                                                .to_string_lossy()
                                                                                .into_owned();

    let resolved = resolve_program_on(&path, "npm").expect("npm.cmd resolves");

    assert!(resolved.to_string_lossy()
                    .to_ascii_lowercase()
                    .ends_with("npm.cmd"),
            "resolved {}",
            resolved.display());
}

/// S1: a relative entry names whatever directory the process happens to be
/// in. Dropped from the merged path whatever the platform.
#[test]
fn relative_process_path_entries_are_dropped() {
    let absolute = std::env::current_dir().expect("cwd").display().to_string();
    let path = search_path_for(&joined(&[".", "bin", &absolute]), "");

    assert_eq!(split(&path).first().map(String::as_str),
               Some(absolute.as_str()),
               "only the absolute entry may lead: {path}");
    assert!(!split(&path).iter()
                         .any(|entry| entry == "." || entry == "bin"),
            "relative entries must be dropped: {path}");
}

/// S1: a tool in a directory named relatively is not resolved, while the
/// same directory named absolutely is - so only the filter explains the
/// miss. The directory lives under the working directory so the relative
/// name points at it.
#[test]
fn a_tool_in_a_relative_path_entry_does_not_resolve() {
    let dir = tempfile::tempdir_in(".").expect("temp dir under cwd");
    write_executable(dir.path(), tool_file());
    let name = dir.path()
                  .file_name()
                  .expect("temp dir has a name")
                  .to_string_lossy()
                  .into_owned();
    let relative = std::path::Path::new(".").join(&name).display().to_string();
    let absolute = std::fs::canonicalize(dir.path()).expect("canonical")
                                                    .display()
                                                    .to_string();

    assert_eq!(resolve_program_on(&joined(&[&relative]), "knot-test-tool"),
               None,
               "a relative entry must not be searched");
    assert!(resolve_program_on(&joined(&[&absolute]), "knot-test-tool").is_some(),
            "control: the same directory named absolutely resolves");
}

/// The file `knot-test-tool` resolves to: itself on Unix, its `.cmd` shim
/// on Windows, where a bare name only matches a `PATHEXT` extension.
fn tool_file() -> &'static str {
    if cfg!(windows) {
        "knot-test-tool.cmd"
    }
    else {
        "knot-test-tool"
    }
}

/// S1: no Unix fallback reaches a Windows search path. With `HOME` unset
/// they were relative (`~\.local\bin` under the cwd) or drive-root-relative
/// (`C:\usr\local\bin`, creatable by any local user).
#[cfg(windows)]
#[test]
fn windows_gets_no_fallback_or_relative_entries() {
    let path = search_path_for("", "");
    let entries = split(&path);

    assert!(entries.iter()
                   .all(|entry| std::path::Path::new(entry).is_absolute()),
            "every entry must be absolute: {entries:?}");
    for planted in [r"\usr\local\bin",
                    r"\opt\homebrew\bin",
                    "/usr/local/bin",
                    "/opt/homebrew/bin"]
    {
        assert!(!entries.iter()
                        .any(|entry| entry.eq_ignore_ascii_case(planted)),
                "{planted} must not be on a Windows search path: {entries:?}");
    }
    assert!(!entries.iter().any(|entry| entry.starts_with('~')),
            "no `~` entry: {entries:?}");
}

/// S1, the case that made it exploitable: a planted `npm.cmd` in a relative
/// PATH entry is not resolved now that `PATHEXT` matches `.cmd` (#620).
#[cfg(windows)]
#[test]
fn a_cmd_shim_in_a_relative_entry_does_not_resolve_on_windows() {
    let dir = tempfile::tempdir_in(".").expect("temp dir under cwd");
    fs::write(dir.path().join("npm.cmd"), b"@echo off\r\n").expect("write");
    let name = dir.path()
                  .file_name()
                  .expect("temp dir has a name")
                  .to_string_lossy()
                  .into_owned();

    assert_eq!(resolve_program_on(&joined(&[&name]), "npm"),
               None,
               "a relative entry must not be searched");
    assert!(resolve_program_on(&dir.path()
                                   .canonicalize()
                                   .expect("canonical")
                                   .display()
                                   .to_string(),
                               "npm").is_some(),
            "control: the same directory named absolutely resolves");
}
