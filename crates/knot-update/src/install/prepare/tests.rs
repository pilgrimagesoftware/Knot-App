use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::error::UpdateError;
use crate::install::test_bundle::{IDENTIFIER, archive, artifact, signed_bundle};
use crate::test_support::FakeTransport;

const URL: &str = "https://dl.test/Knot.app.tar.gz";

/// A running 1.46.1 in `installed`, and a transport serving `identifier`'s
/// 1.47.0 archive.
fn setup(identifier: &str) -> (tempfile::TempDir, PathBuf, FakeTransport, Artifact) {
    let installed = tempfile::tempdir().expect("installed");
    let running = signed_bundle(installed.path(), "Knot.app", IDENTIFIER, "1.46.1");
    let release = tempfile::tempdir().expect("release");
    let body = archive(&signed_bundle(release.path(), "Knot.app", identifier, "1.47.0"));
    let artifact = artifact(URL, &body);
    (installed, running, FakeTransport::default().with(URL, &body), artifact)
}

fn version() -> Version {
    Version::new(1, 47, 0)
}

#[test]
fn stages_a_verified_bundle() {
    let (installed, running, transport, artifact) = setup(IDENTIFIER);
    let prepared = prepare(&transport, &artifact, &running, &version()).expect("prepared");
    assert_eq!(prepared.staging,
               installed.path().join(".Knot.app.update-1.47.0"));
    assert!(prepared.staging
                    .join("Knot.app/Contents/Info.plist")
                    .is_file());
    assert!(!prepared.staging
                     .join(crate::consts::STAGED_ARCHIVE)
                     .exists());
}

#[test]
fn an_unwritable_folder_downloads_nothing() {
    // SAFETY: `geteuid` takes no arguments and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        return; // root writes through any mode bits
    }
    let (installed, running, transport, artifact) = setup(IDENTIFIER);
    let mode = |bits| std::fs::Permissions::from_mode(bits);
    std::fs::set_permissions(installed.path(), mode(0o555)).expect("chmod");
    let result = prepare(&transport, &artifact, &running, &version());
    std::fs::set_permissions(installed.path(), mode(0o755)).expect("chmod");
    assert!(matches!(result, Err(UpdateError::NotWritable { .. })),
            "{result:?}");
    assert_eq!(transport.requests(), 0);
}

#[test]
fn a_mismatched_bundle_is_removed_and_the_running_copy_kept() {
    let (installed, running, transport, artifact) = setup("app.other");
    let result = prepare(&transport, &artifact, &running, &version());
    assert!(matches!(result, Err(UpdateError::BundleMismatch(_))),
            "{result:?}");
    assert!(!installed.path().join(".Knot.app.update-1.47.0").exists());
    check(&running,
          &Expected { identifier: IDENTIFIER.to_owned(),
                      version:    Version::new(1, 46, 1),
                      team_id:    None, }).expect("running copy intact");
}
