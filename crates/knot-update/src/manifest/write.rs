//! Writing a manifest: the inverse of [`Manifest::parse`], through the same
//! raw types, so the release side and the parser share one schema (D9).

use time::format_description::well_known::Rfc3339;

use super::{Manifest, RawAdvisory, RawArtifact, RawManifest, RawSecurity};
use crate::consts::SUPPORTED_SCHEMA;
use crate::error::{Result, UpdateError};

impl Manifest {
    /// The manifest as `latest.json`: pretty-printed, newline-terminated,
    /// schema [`SUPPORTED_SCHEMA`]. `rejected` describes a parse and is not
    /// written.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Malformed`] if `pub_date` can't be written as RFC 3339
    /// (a year outside 0000-9999).
    pub(crate) fn to_json(&self) -> Result<Vec<u8>> {
        let pub_date = self.pub_date
                           .format(&Rfc3339)
                           .map_err(|error| UpdateError::Malformed(format!("pub_date: {error}")))?;
        let raw = RawManifest { schema: SUPPORTED_SCHEMA,
                                version: self.version.to_string(),
                                pub_date,
                                notes_url: self.notes_url.clone(),
                                security: RawSecurity { advisories: self.advisories
                                                                        .iter()
                                                                        .map(|advisory| {
                                                                            RawAdvisory {
                                    id:       advisory.id.as_str().to_owned(),
                                    fixed_in: advisory.fixed_in.to_string(),
                                }
                                                                        })
                                                                        .collect(), },
                                platforms: self.platforms
                                               .iter()
                                               .map(|(key, artifact)| {
                                                   (key.clone(),
                                                    RawArtifact { url:    artifact.url.clone(),
                                                                  size:   artifact.size,
                                                                  sha256: hex(&artifact.sha256), })
                                               })
                                               .collect() };
        let mut json = serde_json::to_vec_pretty(&raw).map_err(|error| {
                                                          UpdateError::Malformed(error.to_string())
                                                      })?;
        json.push(b'\n');
        Ok(json)
    }
}

/// Lowercase hex, as the parser's `sha256_hex` reads it.
fn hex(digest: &[u8; 32]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0x0F)]));
    }
    out
}
