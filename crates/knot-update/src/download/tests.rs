use sha2::{Digest, Sha256};

use super::download;
use crate::error::{NetworkError, UpdateError};
use crate::manifest::Artifact;
use crate::test_support::FakeTransport;

const URL: &str = "https://assets.test/Knot.app.tar.gz";
const CONTENT: &[u8] = b"hello knot\n";

fn artifact(size: u64, content_for_digest: &[u8]) -> Artifact {
    Artifact { url: URL.to_owned(),
               size,
               sha256: Sha256::digest(content_for_digest).into() }
}

fn exact() -> Artifact {
    artifact(CONTENT.len() as u64, CONTENT)
}

#[test]
fn exact_match_is_kept() {
    let dir = tempfile::tempdir().expect("temp dir");
    let dest = dir.path().join("Knot.app.tar.gz");

    download(&FakeTransport::default().with(URL, CONTENT),
             &exact(),
             &dest).expect("downloads");

    assert_eq!(std::fs::read(&dest).expect("written"), CONTENT);
}

#[test]
fn truncated_download_leaves_no_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let dest = dir.path().join("Knot.app.tar.gz");
    let transport = FakeTransport::default().with(URL, &CONTENT[..5]);

    assert!(matches!(download(&transport, &exact(), &dest),
                     Err(UpdateError::SizeMismatch { expected: 11 })));
    assert!(!dest.exists());
}

#[test]
fn oversize_download_stops_at_the_limit_and_leaves_no_file() {
    // The body never ends, so a download without the cap would never return.
    let dir = tempfile::tempdir().expect("temp dir");
    let dest = dir.path().join("Knot.app.tar.gz");
    let transport = FakeTransport::default().endless(URL);

    assert!(matches!(download(&transport, &exact(), &dest),
                     Err(UpdateError::SizeMismatch { .. })));
    assert!(!dest.exists());
}

#[test]
fn wrong_digest_leaves_no_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let dest = dir.path().join("Knot.app.tar.gz");
    let transport = FakeTransport::default().with(URL, b"hello kn0t\n");

    assert!(matches!(download(&transport, &exact(), &dest),
                     Err(UpdateError::DigestMismatch)));
    assert!(!dest.exists());
}

#[test]
fn missing_asset_is_a_network_error_and_creates_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let dest = dir.path().join("Knot.app.tar.gz");

    assert!(matches!(download(&FakeTransport::default(), &exact(), &dest),
                     Err(UpdateError::Network(NetworkError::Status(404)))));
    assert!(!dest.exists());
}

#[test]
fn existing_destination_is_refused_and_left_alone() {
    let dir = tempfile::tempdir().expect("temp dir");
    let dest = dir.path().join("Knot.app.tar.gz");
    std::fs::write(&dest, b"someone else's").expect("planted");

    let result = download(&FakeTransport::default().with(URL, CONTENT),
                          &exact(),
                          &dest);

    assert!(matches!(result, Err(UpdateError::Io(ref error)) if error.kind() == std::io::ErrorKind::AlreadyExists));
    assert_eq!(std::fs::read(&dest).expect("still there"),
               b"someone else's");
}

#[cfg(unix)]
#[test]
fn symlink_at_the_destination_is_not_followed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("target");
    std::fs::write(&target, b"untouched").expect("target");
    let dest = dir.path().join("Knot.app.tar.gz");
    std::os::unix::fs::symlink(&target, &dest).expect("symlink");

    assert!(download(&FakeTransport::default().with(URL, CONTENT),
                     &exact(),
                     &dest).is_err());
    assert_eq!(std::fs::read(&target).expect("target"), b"untouched");
}
