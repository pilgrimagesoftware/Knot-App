//! Knot's git calls take no optional locks (#533): a `status` that git would
//! otherwise use to refresh the index leaves the index file as it was.

use std::fs;
use std::time::{Duration, SystemTime};

use knot_git::Runner;

#[test]
fn a_status_does_not_rewrite_the_index() {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        std::process::Command::new("git").args(args)
                                         .current_dir(dir.path())
                                         .output()
                                         .unwrap()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "test@example.com"]);
    git(&["config", "user.name", "Test"]);
    fs::write(dir.path().join("f.txt"), "one\n").unwrap();
    git(&["add", "f.txt"]);
    // Same content, new timestamp: the index's cached stat no longer
    // matches, which is what a refreshing `status` would rewrite.
    let file = fs::File::options().write(true)
                                  .open(dir.path().join("f.txt"))
                                  .unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(5))
        .unwrap();
    let index = dir.path().join(".git/index");
    let before = fs::metadata(&index).unwrap().modified().unwrap();

    Runner::new(dir.path()).run(&["status", "--porcelain=v2"])
                           .unwrap();

    assert_eq!(fs::metadata(&index).unwrap().modified().unwrap(),
               before,
               "status rewrote the index");
}
