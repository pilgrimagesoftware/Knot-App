//! The release manifest, `latest.json` (design D2), and its parser.
//!
//! [`Manifest::parse`] runs only on bytes whose signature has verified
//! ([`crate::Feed::check`]). It is still defensive: the parser is the first
//! code to see the feed, and a release-side bug must fail a check, not
//! crash Knot.

use std::collections::BTreeMap;
use std::fmt;

use semver::Version;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::consts::{MAX_ARTIFACT_BYTES, MAX_MANIFEST_BYTES, SUPPORTED_SCHEMA};
use crate::error::{Result, UpdateError};

mod checks;
mod write;

pub use checks::AdvisoryId;
pub(crate) use checks::{is_release_page, release_page};

/// A parsed, checked manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub version:    Version,
    pub pub_date:   OffsetDateTime,
    /// Always under [`crate::consts::RELEASES_URL`]: a link from the feed
    /// that isn't is replaced by the release page built from `version`.
    pub notes_url:  String,
    /// Every advisory published so far, cumulative (D2). Entries with a
    /// malformed ID or `fixed_in` are left out and listed in `rejected`.
    pub advisories: Vec<Advisory>,
    pub platforms:  BTreeMap<String, Artifact>,
    /// What the parser dropped or replaced, for the caller to log.
    pub rejected:   Vec<Rejected>,
}

/// A published security advisory and the first release that fixes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advisory {
    pub id:       AdvisoryId,
    pub fixed_in: Version,
}

/// One platform's download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    /// HTTPS, checked at parse time.
    pub url:    String,
    /// At most [`MAX_ARTIFACT_BYTES`].
    pub size:   u64,
    pub sha256: [u8; 32],
}

/// A manifest entry the parser refused to use. Logged, never shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejected {
    /// An advisory whose ID isn't `GHSA-xxxx-xxxx-xxxx`.
    AdvisoryId(String),
    /// An advisory whose `fixed_in` isn't a version.
    AdvisoryFixedIn { id: String, fixed_in: String },
    /// A `notes_url` outside the repository's release pages.
    NotesUrl(String),
}

impl fmt::Display for Rejected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AdvisoryId(id) => write!(f, "ignored an advisory with a malformed ID {id:?}"),
            Self::AdvisoryFixedIn { id, fixed_in } => {
                write!(f,
                       "ignored advisory {id:?}: fixed_in {fixed_in:?} is not a version")
            }
            Self::NotesUrl(url) => {
                write!(f,
                       "replaced a release notes URL outside the release pages: {url:?}")
            }
        }
    }
}

impl Manifest {
    /// Parses a manifest.
    ///
    /// Unknown fields are ignored. A `schema` newer than this build reads is
    /// [`UpdateError::UnsupportedSchema`]; anything else unreadable is
    /// [`UpdateError::Malformed`].
    ///
    /// # Errors
    ///
    /// [`UpdateError::FeedTooLarge`] over [`MAX_MANIFEST_BYTES`],
    /// [`UpdateError::UnsupportedSchema`] or [`UpdateError::Malformed`].
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_MANIFEST_BYTES {
            return Err(UpdateError::FeedTooLarge { limit: MAX_MANIFEST_BYTES, });
        }
        // The schema is read on its own first, so a newer format with fields
        // this build can't parse still reports as a newer format.
        let probe: SchemaProbe =
            serde_json::from_slice(bytes).map_err(|error| {
                                             UpdateError::Malformed(error.to_string())
                                         })?;
        match probe.schema {
            SUPPORTED_SCHEMA => {}
            found if found > SUPPORTED_SCHEMA => {
                return Err(UpdateError::UnsupportedSchema { found,
                                                            supported: SUPPORTED_SCHEMA });
            }
            found => return Err(UpdateError::Malformed(format!("schema {found}"))),
        }
        let raw: RawManifest =
            serde_json::from_slice(bytes).map_err(|error| {
                                             UpdateError::Malformed(error.to_string())
                                         })?;
        Self::from_raw(raw)
    }

    /// The artifact for `platform` (a [`crate::platform::current`] key).
    ///
    /// # Errors
    ///
    /// [`UpdateError::NoArtifactForPlatform`] when the release has none.
    pub fn artifact_for(&self, platform: &str) -> Result<&Artifact> {
        self.platforms
            .get(platform)
            .ok_or_else(|| UpdateError::NoArtifactForPlatform { platform: platform.to_owned(), })
    }

    fn from_raw(raw: RawManifest) -> Result<Self> {
        let version = Version::parse(&raw.version).map_err(|error| {
                          UpdateError::Malformed(format!("version {:?}: {error}", raw.version))
                      })?;
        let pub_date = OffsetDateTime::parse(&raw.pub_date, &Rfc3339).map_err(|error| {
                           UpdateError::Malformed(format!("pub_date {:?}: {error}", raw.pub_date))
                       })?;
        let mut rejected = Vec::new();
        let notes_url = if checks::is_release_page(&raw.notes_url) {
            raw.notes_url
        }
        else {
            rejected.push(Rejected::NotesUrl(raw.notes_url));
            checks::release_page(&version)
        };
        let advisories = raw.security
                            .advisories
                            .into_iter()
                            .filter_map(|advisory| checks::advisory(advisory, &mut rejected))
                            .collect();
        let platforms = raw.platforms
                           .into_iter()
                           .map(|(key, artifact)| Ok((key, artifact_from(artifact)?)))
                           .collect::<Result<_>>()?;
        Ok(Self { version,
                  pub_date,
                  notes_url,
                  advisories,
                  platforms,
                  rejected })
    }
}

fn artifact_from(raw: RawArtifact) -> Result<Artifact> {
    if !raw.url.starts_with("https://") {
        return Err(UpdateError::Malformed(format!("artifact URL {:?} is not HTTPS", raw.url)));
    }
    if raw.size > MAX_ARTIFACT_BYTES {
        return Err(UpdateError::Malformed(format!("artifact size {} is over the limit",
                                                  raw.size)));
    }
    let sha256 = checks::sha256_hex(&raw.sha256).ok_or_else(|| {
                     UpdateError::Malformed(format!("artifact digest {:?}", raw.sha256))
                 })?;
    Ok(Artifact { url: raw.url,
                  size: raw.size,
                  sha256 })
}

#[derive(Deserialize)]
struct SchemaProbe {
    schema: u64,
}

#[derive(Deserialize, Serialize)]
struct RawManifest {
    /// Read by [`SchemaProbe`] first; kept here so writing emits it.
    schema:    u64,
    version:   String,
    pub_date:  String,
    notes_url: String,
    #[serde(default)]
    security:  RawSecurity,
    platforms: BTreeMap<String, RawArtifact>,
}

#[derive(Deserialize, Serialize, Default)]
struct RawSecurity {
    #[serde(default)]
    advisories: Vec<RawAdvisory>,
}

#[derive(Deserialize, Serialize)]
struct RawAdvisory {
    id:       String,
    fixed_in: String,
}

#[derive(Deserialize, Serialize)]
struct RawArtifact {
    url:    String,
    size:   u64,
    sha256: String,
}

#[cfg(test)]
#[path = "manifest/tests.rs"]
mod tests;
