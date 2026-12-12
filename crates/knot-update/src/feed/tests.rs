use semver::Version;
use time::OffsetDateTime;
use time::macros::datetime;

use super::{CheckOutcome, Checked, Feed, FeedUrls, NotPublished};
use crate::consts::MAX_MANIFEST_BYTES;
use crate::decision::Decision;
use crate::error::UpdateError;
use crate::keys::TrustedKeys;
use crate::test_support::{
    FakeTransport, MANIFEST, MANIFEST_URL, SIGNATURE, SIGNATURE_URL, TEST_KEY,
};

/// The fixture's `pub_date`.
const PUBLISHED: OffsetDateTime = datetime!(2026-12-15 17:00 UTC);

fn feed(transport: FakeTransport) -> Feed<FakeTransport> {
    let keys = TrustedKeys::from_base64(&[TEST_KEY]).expect("the test key parses");
    Feed::new(transport, keys).with_urls(FeedUrls { manifest:  MANIFEST_URL.to_owned(),
                                                    signature: SIGNATURE_URL.to_owned(), })
                              .for_platform(Some("darwin-aarch64"))
}

fn checked(outcome: crate::Result<CheckOutcome>) -> Checked {
    match outcome {
        Ok(CheckOutcome::Checked(checked)) => *checked,
        other => panic!("expected a verified manifest, got {other:?}"),
    }
}

fn running(version: &str) -> Version {
    Version::parse(version).expect("a version")
}

#[test]
fn verified_newer_manifest_is_offered() {
    let feed = feed(FakeTransport::signed_fixture());

    let checked = checked(feed.check(&running("1.46.1"), PUBLISHED));

    let Decision::Available(offer) = checked.decision
    else {
        panic!("expected an offer");
    };
    assert_eq!(offer.version, running("1.47.0"));
    // The fixture's advisory is fixed in 1.46.2.
    assert!(offer.is_security());
    assert_eq!(checked.artifact.size, 11);
    assert!(!checked.stale);
}

#[test]
fn keeps_the_bytes_it_verified_for_the_replace_helper() {
    let feed = feed(FakeTransport::signed_fixture());

    let checked = checked(feed.check(&running("1.46.1"), PUBLISHED));

    assert_eq!(checked.signed.manifest, MANIFEST);
    assert_eq!(checked.signed.signature, SIGNATURE);
}

#[test]
fn same_version_is_up_to_date() {
    let feed = feed(FakeTransport::signed_fixture());

    let checked = checked(feed.check(&running("1.47.0"), PUBLISHED));

    assert_eq!(checked.decision, Decision::UpToDate);
}

#[test]
fn no_keys_makes_no_request() {
    let keys = TrustedKeys::from_base64(&[]).expect("empty");
    let feed = Feed::new(FakeTransport::signed_fixture(), keys);

    let outcome = feed.check(&running("1.46.1"), PUBLISHED);

    assert!(matches!(outcome,
                     Ok(CheckOutcome::NotPublished(NotPublished::NoKeys))));
    assert_eq!(feed.transport().requests(), 0);
}

#[test]
fn missing_manifest_is_not_published_not_an_error() {
    let feed = feed(FakeTransport::signed_fixture().without(MANIFEST_URL));

    assert!(matches!(feed.check(&running("1.46.1"), PUBLISHED),
                     Ok(CheckOutcome::NotPublished(NotPublished::NoFeed))));
}

#[test]
fn manifest_without_signature_fails() {
    let feed = feed(FakeTransport::signed_fixture().without(SIGNATURE_URL));

    assert!(matches!(feed.check(&running("1.46.1"), PUBLISHED),
                     Err(UpdateError::MissingSignature)));
}

#[test]
fn tampered_manifest_fails_with_a_signature_error() {
    let mut tampered = MANIFEST.to_vec();
    tampered[40] ^= 0x01;
    let feed = feed(FakeTransport::signed_fixture().with(MANIFEST_URL, &tampered));

    assert!(matches!(feed.check(&running("1.46.1"), PUBLISHED),
                     Err(UpdateError::BadSignature)));
}

#[test]
fn signature_is_checked_before_the_manifest_is_parsed() {
    // An unsigned manifest in a newer format: a parser-first check would
    // report the schema.
    let feed = feed(FakeTransport::signed_fixture().with(MANIFEST_URL, br#"{"schema":2}"#));

    assert!(matches!(feed.check(&running("1.46.1"), PUBLISHED),
                     Err(UpdateError::BadSignature)));
}

#[test]
fn oversize_feed_is_refused_without_reading_it_whole() {
    // The body never ends, so reading it whole would hang.
    let feed = feed(FakeTransport::signed_fixture().endless(MANIFEST_URL));

    assert!(matches!(feed.check(&running("1.46.1"), PUBLISHED),
                     Err(UpdateError::FeedTooLarge { limit: MAX_MANIFEST_BYTES, })));
}

#[test]
fn oversize_signature_is_refused() {
    let feed = feed(FakeTransport::signed_fixture().endless(SIGNATURE_URL));

    assert!(matches!(feed.check(&running("1.46.1"), PUBLISHED),
                     Err(UpdateError::FeedTooLarge { .. })));
}

#[test]
fn old_pub_date_is_stale() {
    let feed = feed(FakeTransport::signed_fixture());

    let checked = checked(feed.check(&running("1.46.1"), datetime!(2027-03-15 17:00 UTC)));

    assert!(checked.stale);
}

#[test]
fn platform_without_an_artifact_fails() {
    let feed = feed(FakeTransport::signed_fixture()).for_platform(Some("linux-aarch64"));

    assert!(matches!(feed.check(&running("1.46.1"), PUBLISHED),
                     Err(UpdateError::NoArtifactForPlatform { .. })));
}

#[test]
fn unsupported_target_fails() {
    let feed = feed(FakeTransport::signed_fixture()).for_platform(None);

    assert!(matches!(feed.check(&running("1.46.1"), PUBLISHED),
                     Err(UpdateError::NoArtifactForPlatform { .. })));
}
