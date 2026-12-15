use std::ffi::OsString;
use std::path::{Path, PathBuf};

use semver::Version;
use sha2::{Digest, Sha256};
use time::macros::datetime;

use super::args::{self, PreviousFiles};
use super::{ArtifactFile, MakeFeedError, Previous, Release, build, carry, run};
use crate::consts::PLATFORM_KEYS;
use crate::error::UpdateError;
use crate::feed::SignedFeed;
use crate::keys::TrustedKeys;
use crate::manifest::{Advisory, AdvisoryId, Manifest, Rejected};
use crate::test_support::{MANIFEST, SIGNATURE, TEST_KEY};

const OTHER_KEY_SIGNATURE: &str =
    include_str!("../../tests/fixtures/latest.json.other-key.minisig");
const ARCHIVE: &[u8] = b"not really a tar.gz";
/// The fixture's advisory, fixed in 1.46.2.
const PRIOR_ADVISORY: &str = "GHSA-2c4v-9wx8-q3mp";
const NEW_ADVISORY: &str = "GHSA-7x9q-m2pc-hj4v";

fn keys() -> TrustedKeys {
    TrustedKeys::from_base64(&[TEST_KEY]).expect("the test key parses")
}

fn version(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

fn advisory(id: &str, fixed_in: &str) -> Advisory {
    Advisory { id:       AdvisoryId::parse(id).expect("a GHSA ID"),
               fixed_in: version(fixed_in), }
}

fn signed_fixture() -> Previous {
    Previous::Signed(SignedFeed { manifest:  MANIFEST.to_vec(),
                                  signature: SIGNATURE.to_owned(), })
}

/// An archive named as the release workflow names it, in `dir`.
fn archive(dir: &Path, bytes: &[u8]) -> PathBuf {
    let path = dir.join("Knot_1.48.0_aarch64.app.tar.gz");
    std::fs::write(&path, bytes).expect("writes the archive");
    path
}

fn release(dir: &Path) -> Release {
    Release { version:    version("1.48.0"),
              notes_url:  None,
              pub_date:   datetime!(2027-01-05 17:00 UTC),
              previous:   signed_fixture(),
              advisories: vec![advisory(NEW_ADVISORY, "1.48.0")],
              artifacts:  vec![ArtifactFile { platform: "darwin-aarch64".to_owned(),
                                              path:     archive(dir, ARCHIVE), }], }
}

#[test]
fn output_parses_with_digests_from_the_files_and_prior_advisories() {
    let dir = tempfile::tempdir().expect("a temp dir");

    let json = build(&release(dir.path()), &keys()).expect("builds");

    let manifest = Manifest::parse(&json).expect("parses with the updater's parser");
    assert_eq!(manifest.version, version("1.48.0"));
    assert_eq!(manifest.notes_url,
               "https://github.com/pilgrimagesoftware/Knot-App/releases/tag/v1.48.0");
    let artifact = manifest.artifact_for("darwin-aarch64").expect("has macOS");
    assert_eq!(artifact.sha256, <[u8; 32]>::from(Sha256::digest(ARCHIVE)));
    assert_eq!(artifact.size, ARCHIVE.len() as u64);
    assert_eq!(artifact.url,
               "https://github.com/pilgrimagesoftware/Knot-App/releases/download/v1.48.0/\
                Knot_1.48.0_aarch64.app.tar.gz");
    assert_eq!(manifest.advisories,
               [advisory(PRIOR_ADVISORY, "1.46.2"),
                advisory(NEW_ADVISORY, "1.48.0")]);
    assert_eq!(manifest.rejected, []);
}

#[test]
fn previous_manifest_signed_by_an_unknown_key_is_refused() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut release = release(dir.path());
    release.previous = Previous::Signed(SignedFeed { manifest:  MANIFEST.to_vec(),
                                                     signature: OTHER_KEY_SIGNATURE.to_owned(), });

    assert!(matches!(build(&release, &keys()),
                     Err(MakeFeedError::PreviousSignature(UpdateError::UnknownKey))));
}

#[test]
fn previous_manifest_changed_after_signing_is_refused() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut release = release(dir.path());
    // Dropping the advisory is exactly the edit that must not get through.
    let tampered =
        String::from_utf8(MANIFEST.to_vec()).expect("UTF-8")
                                            .replace(PRIOR_ADVISORY, "GHSA-2222-2222-2222");
    release.previous = Previous::Signed(SignedFeed { manifest:  tampered.into_bytes(),
                                                     signature: SIGNATURE.to_owned(), });

    assert!(matches!(build(&release, &keys()),
                     Err(MakeFeedError::PreviousSignature(UpdateError::BadSignature))));
}

#[test]
fn first_release_carries_nothing() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut release = release(dir.path());
    release.previous = Previous::FirstRelease;

    let manifest = Manifest::parse(&build(&release, &keys()).expect("builds")).expect("parses");

    assert_eq!(manifest.advisories, [advisory(NEW_ADVISORY, "1.48.0")]);
}

#[test]
fn previous_manifest_newer_than_the_release_is_refused() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut release = release(dir.path());
    release.version = version("1.46.9");
    release.advisories.clear();

    assert!(matches!(build(&release, &keys()),
                     Err(MakeFeedError::PreviousNewer { .. })));
}

#[test]
fn previous_manifest_with_dropped_entries_is_refused() {
    let mut previous = Manifest::parse(MANIFEST).expect("parses");
    previous.rejected = vec![Rejected::AdvisoryId("GHSA-nope".to_owned())];

    assert!(matches!(carry(previous, &version("1.48.0")),
                     Err(MakeFeedError::PreviousRejected(rejected)) if rejected.len() == 1));
}

#[test]
fn carry_refuses_a_newer_previous_and_keeps_an_equal_one() {
    let previous = Manifest::parse(MANIFEST).expect("parses");

    assert!(matches!(carry(previous.clone(), &version("1.46.9")),
                     Err(MakeFeedError::PreviousNewer { .. })));
    assert_eq!(carry(previous, &version("1.47.0")).expect("a re-sign"),
               [advisory(PRIOR_ADVISORY, "1.46.2")]);
}

#[test]
fn re_signing_the_same_release_keeps_digests_and_adds_the_advisory() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut release = release(dir.path());
    release.version = version("1.47.0");
    // Re-adding a published advisory with the same fix is a no-op.
    release.advisories = vec![advisory(PRIOR_ADVISORY, "1.46.2"),
                              advisory(NEW_ADVISORY, "1.47.0")];

    let manifest = Manifest::parse(&build(&release, &keys()).expect("builds")).expect("parses");

    assert_eq!(manifest.advisories,
               [advisory(PRIOR_ADVISORY, "1.46.2"),
                advisory(NEW_ADVISORY, "1.47.0")]);
}

#[test]
fn advisory_contradicting_the_previous_manifest_is_refused() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut release = release(dir.path());
    release.advisories = vec![advisory(PRIOR_ADVISORY, "1.47.0")];

    assert!(matches!(build(&release, &keys()),
                     Err(MakeFeedError::ConflictingAdvisory { .. })));
}

#[test]
fn advisory_fixed_after_the_release_is_refused() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut release = release(dir.path());
    release.advisories = vec![advisory(NEW_ADVISORY, "1.48.1")];

    assert!(matches!(build(&release, &keys()),
                     Err(MakeFeedError::AdvisoryNotFixed { .. })));
}

#[test]
fn notes_url_outside_the_release_pages_is_refused() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut release = release(dir.path());
    release.notes_url = Some("https://example.com/releases/".to_owned());

    assert!(matches!(build(&release, &keys()), Err(MakeFeedError::NotesUrl(_))));
}

#[test]
fn artifact_problems_are_refused() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let base = release(dir.path());
    let refused = |artifacts: Vec<ArtifactFile>| {
        let mut release = base.clone();
        release.artifacts = artifacts;
        build(&release, &keys()).expect_err("refused")
    };
    let mac = base.artifacts[0].clone();
    let file = |platform: &str, path: PathBuf| ArtifactFile { platform: platform.to_owned(),
                                                              path };

    assert!(matches!(refused(vec![]), MakeFeedError::NoArtifacts));
    assert!(matches!(refused(vec![file("freebsd-riscv64", mac.path.clone())]),
                     MakeFeedError::UnknownPlatform(_)));
    assert!(matches!(refused(vec![mac.clone(), mac.clone()]),
                     MakeFeedError::DuplicatePlatform(_)));
    assert!(matches!(refused(vec![file("darwin-aarch64", dir.path().join("missing.tar.gz"))]),
                     MakeFeedError::Artifact { .. }));
    let empty = dir.path().join("empty.tar.gz");
    std::fs::write(&empty, b"").expect("writes");
    assert!(matches!(refused(vec![file("darwin-aarch64", empty)]),
                     MakeFeedError::EmptyArtifact(_)));
    let spaced = dir.path().join("Knot 1.48.0.tar.gz");
    std::fs::write(&spaced, ARCHIVE).expect("writes");
    assert!(matches!(refused(vec![file("darwin-aarch64", spaced)]),
                     MakeFeedError::AssetName(_)));
}

#[test]
fn every_release_platform_is_a_known_key() {
    if let Some(platform) = crate::platform::current() {
        assert!(PLATFORM_KEYS.contains(&platform));
    }
}

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

#[test]
fn parses_a_full_command_line() {
    let command = args::parse(os(&["--version",
                                   "1.48.0",
                                   "--previous",
                                   "prev/latest.json",
                                   "--previous-signature",
                                   "prev/latest.json.minisig",
                                   "--advisory",
                                   &format!("{NEW_ADVISORY}=1.48.0"),
                                   "--artifact",
                                   "darwin-aarch64=dist/Knot.tar.gz",
                                   "--pub-date",
                                   "2027-01-05T17:00:00Z",
                                   "--out",
                                   "latest.json"])).expect("parses");

    assert_eq!(command.version, version("1.48.0"));
    assert_eq!(command.previous,
               PreviousFiles::Signed { manifest:  "prev/latest.json".into(),
                                       signature: "prev/latest.json.minisig".into(), });
    assert_eq!(command.advisories, [advisory(NEW_ADVISORY, "1.48.0")]);
    assert_eq!(command.artifacts,
               [ArtifactFile { platform: "darwin-aarch64".to_owned(),
                               path:     "dist/Knot.tar.gz".into(), }]);
    assert_eq!(command.pub_date, Some(datetime!(2027-01-05 17:00 UTC)));
    assert_eq!(command.out, PathBuf::from("latest.json"));
}

#[test]
fn the_previous_manifest_or_first_release_must_be_said_once() {
    let base = ["--version", "1.48.0", "--out", "latest.json"];
    let with = |extra: &[&str]| args::parse(os(&[&base[..], extra].concat()));

    assert!(matches!(with(&[]), Err(MakeFeedError::Usage(_))));
    assert!(matches!(with(&["--previous", "a"]), Err(MakeFeedError::Usage(_))));
    assert!(matches!(with(&["--first-release",
                            "--previous",
                            "a",
                            "--previous-signature",
                            "b"]),
                     Err(MakeFeedError::Usage(_))));
    assert!(with(&["--first-release"]).is_ok());
}

#[test]
fn malformed_options_are_usage_errors() {
    let refused = |args: &[&str]| matches!(args::parse(os(args)), Err(MakeFeedError::Usage(_)));

    assert!(refused(&["--first-release", "--out", "x"]));
    assert!(refused(&["--version", "1.48", "--first-release", "--out", "x"]));
    assert!(refused(&["--version",
                      "1.48.0",
                      "--version",
                      "1.48.0",
                      "--first-release",
                      "--out",
                      "x"]));
    assert!(refused(&["--version",
                      "1.48.0",
                      "--first-release",
                      "--out",
                      "x",
                      "--advisory",
                      "CVE-2026-1=1.48.0"]));
    assert!(refused(&["--version",
                      "1.48.0",
                      "--first-release",
                      "--out",
                      "x",
                      "--artifact",
                      "darwin-aarch64"]));
    assert!(refused(&["--version",
                      "1.48.0",
                      "--first-release",
                      "--out",
                      "x",
                      "--bogus",
                      "y"]));
    assert!(refused(&["--version"]));
}

#[test]
fn run_writes_the_manifest_from_files() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let previous = dir.path().join("previous.json");
    let signature = dir.path().join("previous.json.minisig");
    std::fs::write(&previous, MANIFEST).expect("writes");
    std::fs::write(&signature, SIGNATURE).expect("writes");
    let out = dir.path().join("latest.json");
    let artifact = format!("darwin-aarch64={}", archive(dir.path(), ARCHIVE).display());
    let path = |p: &Path| p.display().to_string();

    run(os(&["--version",
             "1.48.0",
             "--previous",
             &path(&previous),
             "--previous-signature",
             &path(&signature),
             "--artifact",
             &artifact,
             "--out",
             &path(&out)]),
        &keys()).expect("runs");

    let manifest = Manifest::parse(&std::fs::read(&out).expect("written")).expect("parses");
    assert_eq!(manifest.advisories, [advisory(PRIOR_ADVISORY, "1.46.2")]);
}

#[test]
fn run_writes_nothing_when_the_build_fails() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let out = dir.path().join("latest.json");

    let result = run(os(&["--version",
                          "1.48.0",
                          "--first-release",
                          "--out",
                          &out.display().to_string()]),
                     &keys());

    assert!(matches!(result, Err(MakeFeedError::NoArtifacts)));
    assert!(!out.exists());
}
