use std::fs;

use super::walked_paths;

/// The walk goes up from the folder and stops at the first `.git`, which is
/// the one git uses; nothing above it can change where the folder leads.
#[test]
fn the_walk_stops_at_the_first_git() {
    let root = tempfile::tempdir().unwrap();
    let repo = root.path().join("repo");
    let folder = repo.join("a").join("b");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir(repo.join(".git")).unwrap();

    assert_eq!(walked_paths(&folder),
               [folder.join(".git"),
                repo.join("a").join(".git"),
                repo.join(".git")]);
}
