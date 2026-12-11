use semver::Version;

use super::{Decision, decide};
use crate::manifest::{Advisory, AdvisoryId, Manifest};
use crate::test_support::MANIFEST;

fn v(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

fn manifest(version: &str, advisories: &[(&str, &str)]) -> Manifest {
    let mut manifest = Manifest::parse(MANIFEST).expect("parses");
    manifest.version = v(version);
    manifest.advisories =
        advisories.iter()
                  .map(|(id, fixed_in)| Advisory { id:       AdvisoryId::parse(id).expect("GHSA"),
                                                   fixed_in: v(fixed_in), })
                  .collect();
    manifest
}

const GHSA_A: &str = "GHSA-2c4v-9wx8-q3mp";
const GHSA_B: &str = "GHSA-3f5g-8hj7-r4vw";

#[test]
fn equal_version_is_up_to_date() {
    assert_eq!(decide(&v("1.47.0"), &manifest("1.47.0", &[])),
               Decision::UpToDate);
}

#[test]
fn replayed_older_manifest_is_up_to_date() {
    assert_eq!(decide(&v("1.48.0"), &manifest("1.47.0", &[])),
               Decision::UpToDate);
}

#[test]
fn newer_version_is_offered() {
    let Decision::Available(offer) = decide(&v("1.46.1"), &manifest("1.47.0", &[]))
    else {
        panic!("expected an offer");
    };

    assert_eq!(offer.version, v("1.47.0"));
    assert!(!offer.is_security());
}

#[test]
fn release_is_newer_than_its_prerelease() {
    assert!(matches!(decide(&v("1.47.0-rc.1"), &manifest("1.47.0", &[])),
                     Decision::Available(_)));
    assert_eq!(decide(&v("1.47.0"), &manifest("1.47.0-rc.1", &[])),
               Decision::UpToDate);
}

#[test]
fn build_metadata_doesnt_make_a_version_newer() {
    assert_eq!(decide(&v("1.47.0+a"), &manifest("1.47.0+b", &[])),
               Decision::UpToDate);
}

#[test]
fn fix_in_an_earlier_release_than_the_offer_is_a_security_update() {
    // Running 1.45, offered 1.48.0, advisory fixed in 1.47.1.
    let Decision::Available(offer) =
        decide(&v("1.45.0"), &manifest("1.48.0", &[(GHSA_A, "1.47.1")]))
    else {
        panic!("expected an offer");
    };

    assert!(offer.is_security());
    assert_eq!(offer.security,
               vec![AdvisoryId::parse(GHSA_A).expect("GHSA")]);
}

#[test]
fn already_fixed_advisories_are_not_listed() {
    let Decision::Available(offer) = decide(&v("1.47.1"),
                                            &manifest("1.48.0",
                                                      &[(GHSA_A, "1.47.1"), (GHSA_B, "1.48.0")]))
    else {
        panic!("expected an offer");
    };

    assert_eq!(offer.security,
               vec![AdvisoryId::parse(GHSA_B).expect("GHSA")]);
}

#[test]
fn only_already_fixed_advisories_is_an_ordinary_update() {
    let Decision::Available(offer) =
        decide(&v("1.47.1"), &manifest("1.48.0", &[(GHSA_A, "1.47.1")]))
    else {
        panic!("expected an offer");
    };

    assert!(!offer.is_security());
}

#[test]
fn prerelease_of_the_fix_is_not_fixed() {
    let Decision::Available(offer) = decide(&v("1.47.1-rc.1"),
                                            &manifest("1.48.0", &[(GHSA_A, "1.47.1")]))
    else {
        panic!("expected an offer");
    };

    assert!(offer.is_security());
}

#[test]
fn fix_in_a_later_release_than_the_offer_is_not_a_security_update() {
    // Running 1.45, offered 1.46.0, advisory only fixed in 1.47.0: installing
    // the offer wouldn't fix it, so the offer mustn't be flagged or forced.
    let Decision::Available(offer) = decide(&v("1.45.0"),
                                            &manifest("1.46.0",
                                                      &[(GHSA_A, "1.47.0"), (GHSA_B, "1.46.0")]))
    else {
        panic!("expected an offer");
    };

    assert_eq!(offer.security,
               vec![AdvisoryId::parse(GHSA_B).expect("GHSA")]);
}
