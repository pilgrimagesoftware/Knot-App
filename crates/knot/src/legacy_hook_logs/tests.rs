//! The startup cleanup of the old hook log folder, run against a temporary
//! folder standing in for `/tmp/skwad-hooks`.

use std::fs;
use std::os::unix::fs::symlink;

use super::remove_legacy_logs;

#[test]
fn the_users_logs_and_then_the_folder_are_removed() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("skwad-hooks");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("agent-1.log"), "old").unwrap();
    fs::write(folder.join("agent-2.log"), "old").unwrap();

    assert_eq!(remove_legacy_logs(&folder), 2);
    assert!(!folder.exists());
}

#[test]
fn only_log_files_go_and_the_folder_stays_while_anything_else_is_in_it() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("skwad-hooks");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("agent-1.log"), "old").unwrap();
    fs::write(folder.join("notes.txt"), "keep").unwrap();
    fs::create_dir(folder.join("nested.log")).unwrap();

    assert_eq!(remove_legacy_logs(&folder), 1);
    assert!(folder.join("notes.txt").exists());
    assert!(folder.join("nested.log").is_dir());
}

#[test]
fn a_log_that_is_a_link_is_left_and_its_target_untouched() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("skwad-hooks");
    fs::create_dir(&folder).unwrap();
    let target = root.path().join("precious.txt");
    fs::write(&target, "keep").unwrap();
    symlink(&target, folder.join("agent-1.log")).unwrap();

    assert_eq!(remove_legacy_logs(&folder), 0);
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
    assert!(fs::symlink_metadata(folder.join("agent-1.log")).is_ok());
}

#[test]
fn a_folder_that_is_a_link_is_not_followed() {
    let root = tempfile::tempdir().unwrap();
    let elsewhere = root.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::write(elsewhere.join("agent-1.log"), "keep").unwrap();
    let folder = root.path().join("skwad-hooks");
    symlink(&elsewhere, &folder).unwrap();

    assert_eq!(remove_legacy_logs(&folder), 0);
    assert!(elsewhere.join("agent-1.log").exists());
    assert!(fs::symlink_metadata(&folder).is_ok());
}

#[test]
fn a_missing_folder_or_a_file_in_its_place_is_left_alone() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(remove_legacy_logs(&root.path().join("skwad-hooks")), 0);

    let file = root.path().join("skwad-hooks");
    fs::write(&file, "not a folder").unwrap();
    assert_eq!(remove_legacy_logs(&file), 0);
    assert!(file.exists());
}
