use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::consts::{STAGED_ARCHIVE, STAGED_MANIFEST, STAGED_SIGNATURE};
use crate::error::UpdateError;
use crate::feed::SignedFeed;
use crate::install::test_bundle::{IDENTIFIER, archive, artifact, signed_bundle};
use crate::manifest::{Artifact, Manifest};
use crate::test_support::{FakeTransport, MANIFEST, SIGNATURE};

const URL: &str = "https://dl.test/Knot.app.tar.gz";

/// A running 1.46.1 in `installed`, and a transport serving `identifier`'s
/// 1.47.0 archive, offered by the fixture manifest.
fn setup(identifier: &str) -> (tempfile::TempDir, PathBuf, FakeTransport, Checked) {
    let installed = tempfile::tempdir().expect("installed");
    let running = signed_bundle(installed.path(), "Knot.app", IDENTIFIER, "1.46.1");
    let release = tempfile::tempdir().expect("release");
    let body = archive(&signed_bundle(release.path(), "Knot.app", identifier, "1.47.0"));
    let checked = offer(artifact(URL, &body));
    (installed, running, FakeTransport::default().with(URL, &body), checked)
}

/// The fixture's 1.47.0 with `artifact` as this platform's download. The
/// signed bytes are only stored by `prepare`, never verified there.
fn offer(artifact: Artifact) -> Checked {
    let manifest = Manifest::parse(MANIFEST).expect("fixture manifest");
    let decision = crate::decide(&Version::new(1, 46, 1), &manifest);
    Checked { manifest,
              artifact,
              decision,
              stale: false,
              signed: SignedFeed { manifest:  MANIFEST.to_vec(),
                                   signature: SIGNATURE.to_owned(), } }
}

#[test]
fn stages_the_signed_record_and_archive_only() {
    let (installed, running, transport, checked) = setup(IDENTIFIER);
    let prepared = prepare(&transport, &checked, &running).expect("prepared");
    assert_eq!(prepared.staging,
               installed.path().join(".Knot.app.update-1.47.0"));
    assert_eq!(prepared.version, Version::new(1, 47, 0));
    let read = |name| std::fs::read(prepared.staging.join(name)).expect("staged file");
    assert_eq!(read(STAGED_MANIFEST), MANIFEST);
    assert_eq!(read(STAGED_SIGNATURE), SIGNATURE.as_bytes());
    assert_eq!(read(STAGED_ARCHIVE).len() as u64, checked.artifact.size);
    let mut left: Vec<_> =
        std::fs::read_dir(&prepared.staging).expect("read")
                                            .map(|entry| entry.expect("entry").file_name())
                                            .collect();
    left.sort();
    assert_eq!(left,
               [STAGED_MANIFEST, STAGED_SIGNATURE, STAGED_ARCHIVE].map(std::ffi::OsString::from),
               "the checked copy is removed; the helper unpacks its own");
}

#[test]
fn an_unwritable_folder_downloads_nothing() {
    // SAFETY: `geteuid` takes no arguments and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        return; // root writes through any mode bits
    }
    let (installed, running, transport, checked) = setup(IDENTIFIER);
    let mode = |bits| std::fs::Permissions::from_mode(bits);
    std::fs::set_permissions(installed.path(), mode(0o555)).expect("chmod");
    let result = prepare(&transport, &checked, &running);
    std::fs::set_permissions(installed.path(), mode(0o755)).expect("chmod");
    assert!(matches!(result, Err(UpdateError::NotWritable { .. })),
            "{result:?}");
    assert_eq!(transport.requests(), 0);
}

#[test]
fn a_mismatched_bundle_is_removed_and_the_running_copy_kept() {
    let (installed, running, transport, checked) = setup("app.other");
    let result = prepare(&transport, &checked, &running);
    assert!(matches!(result, Err(UpdateError::BundleMismatch(_))),
            "{result:?}");
    assert!(!installed.path().join(".Knot.app.update-1.47.0").exists());
    check(&running,
          &Expected { identifier: IDENTIFIER.to_owned(),
                      version:    Version::new(1, 46, 1),
                      team_id:    None, }).expect("running copy intact");
}
