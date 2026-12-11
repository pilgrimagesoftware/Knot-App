use std::os::unix::fs::PermissionsExt;

use super::*;

fn version() -> Version {
    Version::new(1, 47, 0)
}

/// A temp folder holding an empty `Knot.app`.
fn installed() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().expect("temp dir");
    let bundle = root.path().join("Knot.app");
    std::fs::create_dir(&bundle).expect("bundle");
    (root, bundle)
}

fn running_as_root() -> bool {
    // SAFETY: `geteuid` takes no arguments and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

#[test]
fn creates_a_private_folder_beside_the_bundle() {
    let (root, bundle) = installed();
    let staging = Staging::create(&bundle, &version()).expect("staging");
    assert_eq!(staging.dir(), root.path().join(".Knot.app.update-1.47.0"));
    assert_eq!(staging.bundle(), staging.dir().join("Knot.app"));
    let mode = std::fs::metadata(staging.dir()).expect("metadata")
                                               .permissions()
                                               .mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn a_read_only_parent_is_not_writable() {
    if running_as_root() {
        return; // root writes through any mode bits
    }
    let (root, bundle) = installed();
    std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o555)).expect("chmod");
    let result = Staging::create(&bundle, &version());
    std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o755)).expect("chmod");
    assert!(matches!(result, Err(UpdateError::NotWritable { path }) if path == root.path()));
    assert!(!root.path().join(".Knot.app.update-1.47.0").exists());
}

#[test]
fn an_existing_folder_is_refused_and_left_alone() {
    let (root, bundle) = installed();
    let planted = root.path().join(".Knot.app.update-1.47.0");
    std::fs::create_dir(&planted).expect("planted");
    std::fs::write(planted.join("marker"), "x").expect("marker");
    let result = Staging::create(&bundle, &version());
    assert!(matches!(result, Err(UpdateError::StagingExists { path }) if path == planted));
    assert!(planted.join("marker").exists(),
            "the planted folder was touched");
}

#[test]
fn a_planted_symlink_is_refused_and_not_followed() {
    let (root, bundle) = installed();
    let elsewhere = tempfile::tempdir().expect("elsewhere");
    let planted = root.path().join(".Knot.app.update-1.47.0");
    std::os::unix::fs::symlink(elsewhere.path(), &planted).expect("symlink");
    let result = Staging::create(&bundle, &version());
    assert!(matches!(result, Err(UpdateError::StagingExists { .. })));
    assert_eq!(std::fs::read_dir(elsewhere.path()).expect("read").count(),
               0);
    assert!(std::fs::symlink_metadata(&planted).expect("link")
                                               .is_symlink());
}

#[test]
fn dropping_removes_the_folder_and_keeping_does_not() {
    let (_root, bundle) = installed();
    let dropped = Staging::create(&bundle, &version()).expect("staging");
    let dir = dropped.dir().to_owned();
    drop(dropped);
    assert!(!dir.exists());

    let kept = Staging::create(&bundle, &version()).expect("staging")
                                                   .keep();
    assert!(kept.is_dir());
}

#[test]
fn leftovers_are_removed_without_following_links() {
    let (root, bundle) = installed();
    let kept = Staging::create(&bundle, &version()).expect("staging")
                                                   .keep();
    std::fs::write(kept.join("archive"), "x").expect("file");
    let elsewhere = tempfile::tempdir().expect("elsewhere");
    std::fs::write(elsewhere.path().join("precious"), "x").expect("precious");
    std::os::unix::fs::symlink(elsewhere.path(), root.path().join(".Knot.app.update-9.9.9"))
        .expect("symlink");
    std::fs::create_dir(root.path().join("Other")).expect("other");
    assert_eq!(remove_leftovers(&bundle).expect("removed"), 2);
    assert!(!kept.exists());
    assert!(elsewhere.path().join("precious").exists());
    assert!(bundle.is_dir() && root.path().join("Other").is_dir());
}
