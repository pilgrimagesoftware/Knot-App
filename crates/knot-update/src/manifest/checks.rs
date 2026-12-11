//! The checks on manifest values that become links or labels: advisory IDs,
//! the release notes URL, and digests. Nothing from a manifest is shown or
//! linked unchecked (D2).

use std::fmt;

use semver::Version;

use super::{Advisory, RawAdvisory, Rejected};
use crate::consts::{GHSA_ALPHABET, RELEASES_URL};

/// A GitHub Security Advisory ID, `GHSA-xxxx-xxxx-xxxx`. Only constructed
/// from a string that matches that format, so it is safe to show and to
/// build an advisory link from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AdvisoryId(String);

impl AdvisoryId {
    /// `None` unless `id` is exactly `GHSA-` and three groups of four
    /// characters from GitHub's advisory alphabet, joined by `-`.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        let groups = id.strip_prefix("GHSA-")?;
        let well_formed = groups.len() == 14
                          && groups.split('-').count() == 3
                          && groups.split('-').all(|group| {
                                                  group.len() == 4
                                                  && group.chars()
                                                          .all(|c| GHSA_ALPHABET.contains(c))
                                              });
        well_formed.then(|| Self(id.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AdvisoryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub(super) fn advisory(raw: RawAdvisory, rejected: &mut Vec<Rejected>) -> Option<Advisory> {
    let Some(id) = AdvisoryId::parse(&raw.id)
    else {
        rejected.push(Rejected::AdvisoryId(raw.id));
        return None;
    };
    let Ok(fixed_in) = Version::parse(&raw.fixed_in)
    else {
        rejected.push(Rejected::AdvisoryFixedIn { id:       raw.id,
                                                  fixed_in: raw.fixed_in, });
        return None;
    };
    Some(Advisory { id, fixed_in })
}

/// Whether `url` is one of the repository's release pages: under
/// [`RELEASES_URL`], with a path of plain characters and no `..`.
pub(super) fn is_release_page(url: &str) -> bool {
    url.strip_prefix(RELEASES_URL).is_some_and(|path| {
                                      !path.contains("..")
                                      && path.chars().all(|c| {
                                                         c.is_ascii_alphanumeric()
                                                         || matches!(c, '.' | '-' | '_' | '/')
                                                     })
                                  })
}

/// The release page for `version`, the fallback for a rejected notes URL.
pub(super) fn release_page(version: &Version) -> String {
    format!("{RELEASES_URL}tag/v{version}")
}

/// Decodes 64 hex digits.
pub(super) fn sha256_hex(hex: &str) -> Option<[u8; 32]> {
    // Checked first: `from_str_radix` would also take a sign, as in "+f".
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut digest = [0u8; 32];
    let (pairs, _) = hex.as_bytes().as_chunks::<2>();
    for (byte, pair) in digest.iter_mut().zip(pairs) {
        let pair = std::str::from_utf8(pair).ok()?;
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(digest)
}
