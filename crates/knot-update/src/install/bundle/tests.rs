use super::*;
use crate::install::test_bundle::{IDENTIFIER, signed_bundle, tamper};

fn expected(version: &str, team_id: Option<&str>) -> Expected {
    Expected { identifier: IDENTIFIER.to_owned(),
               version:    Version::parse(version).expect("version"),
               team_id:    team_id.map(str::to_owned), }
}

#[test]
fn accepts_a_matching_signed_bundle() {
    let root = tempfile::tempdir().expect("temp dir");
    let bundle = signed_bundle(root.path(), "Knot.app", IDENTIFIER, "1.47.0");
    check(&bundle, &expected("1.47.0", None)).expect("accepted");
}

#[test]
fn reads_the_running_bundles_identity() {
    let root = tempfile::tempdir().expect("temp dir");
    let bundle = signed_bundle(root.path(), "Knot.app", IDENTIFIER, "1.46.1");
    let version = Version::new(1, 47, 0);
    assert_eq!(Expected::for_update(&bundle, version).expect("expected"),
               expected("1.47.0", None));
}

#[test]
fn refuses_a_bundle_changed_after_signing() {
    let root = tempfile::tempdir().expect("temp dir");
    let bundle = signed_bundle(root.path(), "Knot.app", IDENTIFIER, "1.47.0");
    tamper(&bundle);
    let result = check(&bundle, &expected("1.47.0", None));
    assert!(matches!(result, Err(UpdateError::CodeSignature(_))),
            "{result:?}");
}

#[test]
fn refuses_another_identifier() {
    let root = tempfile::tempdir().expect("temp dir");
    let bundle = signed_bundle(root.path(), "Knot.app", "app.other", "1.47.0");
    let result = check(&bundle, &expected("1.47.0", None));
    assert!(matches!(result, Err(UpdateError::BundleMismatch(_))),
            "{result:?}");
}

#[test]
fn refuses_another_version() {
    let root = tempfile::tempdir().expect("temp dir");
    let bundle = signed_bundle(root.path(), "Knot.app", IDENTIFIER, "1.46.9");
    let result = check(&bundle, &expected("1.47.0", None));
    assert!(matches!(result, Err(UpdateError::BundleMismatch(_))),
            "{result:?}");
}

#[test]
fn a_team_signed_copy_refuses_an_ad_hoc_bundle() {
    let root = tempfile::tempdir().expect("temp dir");
    let bundle = signed_bundle(root.path(), "Knot.app", IDENTIFIER, "1.47.0");
    assert_eq!(team_id(&bundle).expect("team id"), None);
    let result = check(&bundle, &expected("1.47.0", Some("ABCDE12345")));
    assert!(matches!(result, Err(UpdateError::CodeSignature(_))),
            "{result:?}");
}
