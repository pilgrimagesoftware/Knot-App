use super::TrustedKeys;
use crate::consts::PUBLIC_KEYS;
use crate::error::UpdateError;
use crate::test_support::{MANIFEST, OTHER_KEY, SIGNATURE, TEST_KEY};

const LEGACY_SIGNATURE: &str = include_str!("../../tests/fixtures/latest.json.legacy.minisig");
const OTHER_SIGNATURE: &str = include_str!("../../tests/fixtures/latest.json.other-key.minisig");

fn trusted() -> TrustedKeys {
    TrustedKeys::from_base64(&[TEST_KEY]).expect("the test key parses")
}

#[test]
fn valid_signature_verifies() {
    assert!(trusted().verify(MANIFEST, SIGNATURE).is_ok());
}

#[test]
fn any_trusted_key_may_sign() {
    let keys = TrustedKeys::from_base64(&[OTHER_KEY, TEST_KEY]).expect("parse");

    assert!(keys.verify(MANIFEST, SIGNATURE).is_ok());
}

#[test]
fn one_flipped_byte_is_a_bad_signature() {
    let mut tampered = MANIFEST.to_vec();
    tampered[40] ^= 0x01;

    assert!(matches!(trusted().verify(&tampered, SIGNATURE),
                     Err(UpdateError::BadSignature)));
}

#[test]
fn other_key_is_unknown() {
    assert!(matches!(trusted().verify(MANIFEST, OTHER_SIGNATURE),
                     Err(UpdateError::UnknownKey)));
}

#[test]
fn legacy_signature_is_bad_even_from_a_trusted_key() {
    assert!(matches!(trusted().verify(MANIFEST, LEGACY_SIGNATURE),
                     Err(UpdateError::BadSignature)));
}

#[test]
fn tampered_trusted_comment_is_a_bad_signature() {
    let tampered = SIGNATURE.replace("timestamp:0", "timestamp:1");

    assert!(matches!(trusted().verify(MANIFEST, &tampered),
                     Err(UpdateError::BadSignature)));
}

#[test]
fn garbage_signature_is_bad() {
    for garbage in ["",
                    "untrusted comment: x\n",
                    "untrusted comment: x\n!!!\n",
                    "\u{0}"]
    {
        assert!(matches!(trusted().verify(MANIFEST, garbage),
                         Err(UpdateError::BadSignature)),
                "{garbage:?}");
    }
}

#[test]
fn no_keys_trusts_nothing() {
    let keys = TrustedKeys::from_base64(&[]).expect("empty is valid");

    assert!(keys.is_empty());
    assert!(matches!(keys.verify(MANIFEST, SIGNATURE),
                     Err(UpdateError::UnknownKey)));
}

#[test]
fn non_ed25519_or_garbage_keys_are_invalid() {
    // A post-quantum (`SL`) key header with an Ed25519-sized body: refused by
    // the tag check whatever the crate would make of it.
    let slh_dsa = "U0wREREREREREdBKsjJ0K7SrOhNovUYV5ObQIkq3GgFrr4UgozLJd4c3";
    for bad in [slh_dsa, "not base64", ""] {
        assert!(matches!(TrustedKeys::from_base64(&[bad]),
                         Err(UpdateError::InvalidKey)),
                "{bad}");
    }
}

#[test]
fn builtin_keys_parse() {
    // Stays meaningful once task 2.3 fills `PUBLIC_KEYS`: every built-in key
    // must be a minisign Ed25519 key, and the test keys must never be among
    // them.
    assert!(TrustedKeys::builtin().is_ok());
    assert!(!PUBLIC_KEYS.contains(&TEST_KEY));
    assert!(!PUBLIC_KEYS.contains(&OTHER_KEY));
}
