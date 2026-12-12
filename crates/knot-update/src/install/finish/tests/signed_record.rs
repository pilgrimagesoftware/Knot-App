//! The helper against the real signed record (Security M1): a same-user
//! process stages an ad-hoc bundle with Knot's identifier, and the helper
//! must refuse it unless a trusted key signed the manifest for that version
//! and the archive is the one that manifest pins.
//!
//! The record is the committed fixture (`tests/fixtures`), signed with test
//! keys; its `darwin-aarch64` artifact is not this test's archive, so a
//! genuine manifest replayed over a planted archive is refused too.

use super::*;
use crate::consts::{STAGED_MANIFEST, STAGED_SIGNATURE};
use crate::test_support::{MANIFEST, OTHER_KEY, SIGNATURE, TEST_KEY};

const OTHER_KEY_SIGNATURE: &str =
    include_str!("../../../../tests/fixtures/latest.json.other-key.minisig");

/// The fixture's platform, whatever this machine is.
const PLATFORM: &str = "darwin-aarch64";

fn run_trusting(setup: &Setup, keys: &[&str]) -> Result<()> {
    let keys = TrustedKeys::from_base64(keys).expect("keys");
    let signed = |staging: &Path, version: &Version| {
        signed::artifact(staging, &keys, version, Some(PLATFORM))
    };
    run_signed(setup,
               &signed,
               Moves { swap:   &mut swap,
                       rename: &mut plain_rename, })
}

fn stage_record(setup: &Setup, manifest: &[u8], signature: &str) {
    std::fs::write(setup.args.staging.join(STAGED_MANIFEST), manifest).expect("manifest");
    std::fs::write(setup.args.staging.join(STAGED_SIGNATURE), signature).expect("signature");
}

/// An attacker's staging folder: everything `prepare` would leave, a
/// same-identifier ad-hoc bundle already unpacked beside the archive, and
/// no record.
fn planted() -> Setup {
    let setup = setup();
    signed_bundle(&setup.args.staging, "Knot.app", IDENTIFIER, "1.47.0");
    setup
}

#[test]
fn refuses_a_planted_bundle_with_no_signed_manifest() {
    let setup = planted();
    let result = run_trusting(&setup, &[TEST_KEY]);
    assert!(matches!(&result,
                     Err(UpdateError::BadStaging { reason: "it holds no signed manifest",
                                                   .. })),
            "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn refuses_a_forged_manifest() {
    let setup = planted();
    let forged = String::from_utf8(MANIFEST.to_vec()).expect("utf-8")
                                                     .replace("\"size\": 11", "\"size\": 12");
    stage_record(&setup, forged.as_bytes(), SIGNATURE);
    let result = run_trusting(&setup, &[TEST_KEY]);
    assert!(matches!(result, Err(UpdateError::BadSignature)),
            "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn refuses_a_manifest_signed_by_an_untrusted_key() {
    let setup = planted();
    stage_record(&setup, MANIFEST, OTHER_KEY_SIGNATURE);
    let result = run_trusting(&setup, &[TEST_KEY]);
    assert!(matches!(result, Err(UpdateError::UnknownKey)), "{result:?}");
    assert_untouched(&setup);
    // The same record is accepted as far as the signature when its key is
    // trusted: the refusal above is the key, not the fixture.
    let result = run_trusting(&setup, &[OTHER_KEY]);
    assert!(!matches!(result,
                      Err(UpdateError::UnknownKey | UpdateError::BadSignature)),
            "{result:?}");
}

#[test]
fn refuses_a_manifest_for_another_version() {
    let mut setup = planted();
    stage_record(&setup, MANIFEST, SIGNATURE);
    // The fixture is signed for 1.47.0.
    setup.args.version = Version::new(1, 48, 0);
    let result = run_trusting(&setup, &[TEST_KEY]);
    assert!(matches!(&result, Err(UpdateError::BundleMismatch(why)) if why.contains("1.47.0")),
            "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn refuses_a_genuine_manifest_over_an_archive_it_does_not_pin() {
    let setup = planted();
    stage_record(&setup, MANIFEST, SIGNATURE);
    let result = run_trusting(&setup, &[TEST_KEY]);
    assert!(matches!(result,
                     Err(UpdateError::SizeMismatch { .. } | UpdateError::DigestMismatch)),
            "{result:?}");
    assert_untouched(&setup);
}
