use proptest::prelude::*;
use serde_json::{Value, json};

use super::{AdvisoryId, Manifest, Rejected};
use crate::consts::MAX_MANIFEST_BYTES;
use crate::error::UpdateError;

const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/latest.json");

fn fixture() -> Value {
    serde_json::from_slice(FIXTURE).expect("the fixture is JSON")
}

fn parse(value: &Value) -> crate::Result<Manifest> {
    Manifest::parse(&serde_json::to_vec(value).expect("serializes"))
}

#[test]
fn parses_the_fixture() {
    let manifest = Manifest::parse(FIXTURE).expect("parses");

    assert_eq!(manifest.version, semver::Version::new(1, 47, 0));
    assert_eq!(manifest.pub_date.unix_timestamp(), 1_797_354_000);
    assert_eq!(manifest.notes_url,
               "https://github.com/pilgrimagesoftware/Knot-App/releases/tag/v1.47.0");
    assert_eq!(manifest.advisories.len(), 1);
    assert_eq!(manifest.advisories[0].id.as_str(), "GHSA-2c4v-9wx8-q3mp");
    assert_eq!(manifest.advisories[0].fixed_in,
               semver::Version::new(1, 46, 2));
    let artifact = manifest.artifact_for("darwin-aarch64").expect("has macOS");
    assert_eq!(artifact.size, 11);
    assert_eq!(artifact.sha256[..2], [0x5B, 0x89]);
    assert_eq!(manifest.rejected, []);
}

#[test]
fn ignores_unknown_fields() {
    let mut value = fixture();
    value["channel"] = json!("beta");
    value["platforms"]["darwin-aarch64"]["delta"] = json!({ "from": "1.46.0" });

    assert!(parse(&value).is_ok());
}

#[test]
fn newer_schema_is_unsupported_even_if_the_rest_changed_shape() {
    let value = json!({ "schema": 2, "releases": [] });

    assert!(matches!(parse(&value),
                     Err(UpdateError::UnsupportedSchema { found:     2,
                                                          supported: 1, })));
}

#[test]
fn schema_zero_or_missing_is_malformed() {
    let mut value = fixture();
    value["schema"] = json!(0);
    assert!(matches!(parse(&value), Err(UpdateError::Malformed(_))));

    value.as_object_mut().expect("object").remove("schema");
    assert!(matches!(parse(&value), Err(UpdateError::Malformed(_))));
}

#[test]
fn oversize_manifest_is_refused_before_parsing() {
    let len = usize::try_from(MAX_MANIFEST_BYTES).expect("fits") + 1;
    let bytes = vec![b' '; len];

    assert!(matches!(Manifest::parse(&bytes),
                     Err(UpdateError::FeedTooLarge { .. })));
}

#[test]
fn missing_platform_is_no_artifact() {
    let manifest = Manifest::parse(FIXTURE).expect("parses");

    assert!(matches!(manifest.artifact_for("freebsd-riscv64"),
                     Err(UpdateError::NoArtifactForPlatform { .. })));
}

#[test]
fn bad_advisory_id_is_ignored_and_reported() {
    let mut value = fixture();
    value["security"]["advisories"] = json!([
        { "id": "javascript:alert(1)", "fixed_in": "1.46.2" },
        { "id": "GHSA-2c4v-9wx8-q3mp", "fixed_in": "1.46.2" },
    ]);

    let manifest = parse(&value).expect("parses");

    assert_eq!(manifest.advisories.len(), 1);
    assert_eq!(manifest.rejected,
               vec![Rejected::AdvisoryId("javascript:alert(1)".to_owned())]);
}

#[test]
fn bad_fixed_in_is_ignored_and_reported() {
    let mut value = fixture();
    value["security"]["advisories"] = json!([{ "id": "GHSA-2c4v-9wx8-q3mp", "fixed_in": "soon" }]);

    let manifest = parse(&value).expect("parses");

    assert_eq!(manifest.advisories, []);
    assert!(matches!(manifest.rejected.as_slice(),
                     [Rejected::AdvisoryFixedIn { .. }]));
}

#[test]
fn missing_security_section_means_no_advisories() {
    let mut value = fixture();
    value.as_object_mut().expect("object").remove("security");

    assert_eq!(parse(&value).expect("parses").advisories, []);
}

#[test]
fn foreign_notes_url_is_replaced_with_the_release_page() {
    for url in ["https://evil.example/releases/tag/v1.47.0",
                "https://github.com/pilgrimagesoftware/Knot-App/releases/../../evil",
                "https://github.com/pilgrimagesoftware/Knot-App/releases/tag/v1?x=<script>",
                "javascript:alert(1)"]
    {
        let mut value = fixture();
        value["notes_url"] = json!(url);

        let manifest = parse(&value).expect("parses");

        assert_eq!(manifest.notes_url,
                   "https://github.com/pilgrimagesoftware/Knot-App/releases/tag/v1.47.0",
                   "{url}");
        assert_eq!(manifest.rejected, vec![Rejected::NotesUrl(url.to_owned())]);
    }
}

#[test]
fn artifact_must_be_https_bounded_and_hex() {
    let cases = [("url", json!("http://example.com/Knot.tar.gz")),
                 ("size", json!(crate::consts::MAX_ARTIFACT_BYTES + 1)),
                 ("sha256", json!("abc")),
                 ("sha256", json!(format!("+{}", "f".repeat(63))))];
    for (field, bad) in cases {
        let mut value = fixture();
        value["platforms"]["linux-x86_64"][field] = bad;

        assert!(matches!(parse(&value), Err(UpdateError::Malformed(_))),
                "{field}");
    }
}

#[test]
fn bad_version_or_date_is_malformed() {
    for (field, bad) in [("version", "1.47"), ("pub_date", "yesterday")] {
        let mut value = fixture();
        value[field] = json!(bad);

        assert!(matches!(parse(&value), Err(UpdateError::Malformed(_))),
                "{field}");
    }
}

#[test]
fn advisory_id_format() {
    assert!(AdvisoryId::parse("GHSA-2c4v-9wx8-q3mp").is_some());
    for bad in ["GHSA-2c4v-9wx8-q3m",
                "GHSA-2C4V-9WX8-Q3MP",
                "GHSA-2c4v-9wx8-q3mp-",
                "GHSA-2c4v9-wx8-q3mp",
                "GHSA-aaaa-bbbb-cccc",
                "ghsa-2c4v-9wx8-q3mp",
                "CVE-2026-0001"]
    {
        assert!(AdvisoryId::parse(bad).is_none(), "{bad}");
    }
}

proptest! {
    #[test]
    fn parser_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..2048)) {
        drop(Manifest::parse(&bytes));
    }

    #[test]
    fn parser_never_panics_on_json_shaped_input(text in r#"\{"schema":1,"version":"[0-9.a-z-]{0,12}","pub_date":".{0,30}","notes_url":".{0,40}","platforms":\{\}\}"#) {
        drop(Manifest::parse(text.as_bytes()));
    }
}

#[test]
fn written_manifest_parses_back_to_itself() {
    let manifest = Manifest::parse(FIXTURE).expect("parses");

    let written = manifest.to_json().expect("writes");

    assert_eq!(Manifest::parse(&written).expect("parses again"), manifest);
    assert_eq!(written.last(), Some(&b'\n'));
}
