//! Fixtures shared by the unit tests: a manifest signed with a test key
//! (`tests/fixtures/generate.py`). Never release keys.

pub(crate) const MANIFEST: &[u8] = include_bytes!("../tests/fixtures/latest.json");
pub(crate) const SIGNATURE: &str = include_str!("../tests/fixtures/latest.json.minisig");
pub(crate) const TEST_KEY: &str = include_str!("../tests/fixtures/test-key.pub").trim_ascii_end();
pub(crate) const OTHER_KEY: &str = include_str!("../tests/fixtures/other-key.pub").trim_ascii_end();
