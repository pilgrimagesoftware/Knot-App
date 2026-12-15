//! `make-feed`: builds a release's `latest.json` (tasks.md 2.1, design D2
//! and D9). The bin, `src/bin/make-feed.rs`, only parses its command line
//! ([`args`]) and calls [`run`].
//!
//! The manifest is written through [`Manifest::to_json`], the parser's own
//! schema, and parsed back before it is returned, so the output is exactly
//! what Knot will read. It is not signed here: signing is a separate job
//! that holds the key and builds nothing (task 2.4).
//!
//! Advisories are cumulative (D2): every advisory in the previous release's
//! manifest is carried forward, and that manifest is used only after its
//! signature verifies against the built-in keys. A first release, with no
//! previous manifest, has to say so ([`Previous::FirstRelease`]) rather
//! than leave the input out, so a missing file can't drop the advisories.

use std::fs::File;
use std::io::{self, Read};
use std::path::PathBuf;

use semver::Version;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::consts::{CHUNK, MAX_ARTIFACT_BYTES, PLATFORM_KEYS, RELEASE_ASSETS_PATH, RELEASES_URL};
use crate::feed::SignedFeed;
use crate::keys::TrustedKeys;
use crate::manifest::{self, Advisory, Artifact, Manifest};

mod args;
mod error;
mod run;

pub use error::MakeFeedError;
pub use run::run;

/// Everything a manifest is built from.
#[derive(Debug, Clone)]
pub struct Release {
    pub version:    Version,
    /// The release page built from `version` when `None`.
    pub notes_url:  Option<String>,
    pub pub_date:   OffsetDateTime,
    pub previous:   Previous,
    /// Published since the previous release, each with the first version
    /// that fixes it.
    pub advisories: Vec<Advisory>,
    pub artifacts:  Vec<ArtifactFile>,
}

/// The manifest the advisories are carried forward from.
#[derive(Debug, Clone)]
pub enum Previous {
    /// No release has published a feed yet, so there is nothing to carry.
    FirstRelease,
    /// The current `latest.json` and its signature, verified before use.
    Signed(SignedFeed),
}

/// A release asset for one platform. Its size and digest are computed from
/// the file; its URL is the release's asset URL for the file's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactFile {
    /// One of [`PLATFORM_KEYS`].
    pub platform: String,
    pub path:     PathBuf,
}

/// Builds `latest.json` for `release`, verifying the previous manifest
/// against `keys`.
///
/// # Errors
///
/// A previous manifest that doesn't verify, doesn't parse cleanly or is
/// newer than `release`; an advisory not fixed by `release` or whose
/// `fixed_in` contradicts the previous manifest; a notes URL outside the
/// release pages; no artifact, an unknown or repeated platform, or an
/// artifact file that can't be read, is empty, too large, or has a name
/// that can't go in a URL as is.
pub fn build(release: &Release, keys: &TrustedKeys) -> Result<Vec<u8>, MakeFeedError> {
    let notes_url = release.notes_url
                           .clone()
                           .unwrap_or_else(|| manifest::release_page(&release.version));
    if !manifest::is_release_page(&notes_url) {
        return Err(MakeFeedError::NotesUrl(notes_url));
    }
    let mut advisories = carried_advisories(&release.previous, &release.version, keys)?;
    for advisory in &release.advisories {
        add_advisory(&mut advisories, advisory, &release.version)?;
    }
    let manifest = Manifest { version: release.version.clone(),
                              pub_date: release.pub_date,
                              notes_url,
                              advisories,
                              platforms: platforms(&release.version, &release.artifacts)?,
                              rejected: Vec::new() };

    let json = manifest.to_json().map_err(MakeFeedError::Output)?;
    // The parser is the contract: what it reads back must be what was built.
    let parsed = Manifest::parse(&json).map_err(MakeFeedError::Output)?;
    if parsed != manifest {
        return Err(MakeFeedError::RoundTrip);
    }
    Ok(json)
}

/// The previous manifest's advisories, once its signature has verified.
fn carried_advisories(previous: &Previous, version: &Version, keys: &TrustedKeys)
                      -> Result<Vec<Advisory>, MakeFeedError> {
    let Previous::Signed(signed) = previous
    else {
        return Ok(Vec::new());
    };
    keys.verify(&signed.manifest, &signed.signature)
        .map_err(MakeFeedError::PreviousSignature)?;
    let previous = Manifest::parse(&signed.manifest).map_err(MakeFeedError::PreviousManifest)?;
    carry(previous, version)
}

/// The advisories of a verified previous manifest, if it can be built on.
fn carry(previous: Manifest, version: &Version) -> Result<Vec<Advisory>, MakeFeedError> {
    // Carrying only the entries that parsed would drop the rest silently.
    if !previous.rejected.is_empty() {
        return Err(MakeFeedError::PreviousRejected(previous.rejected));
    }
    // Equal is a re-sign of the same release (task 2.5).
    if previous.version > *version {
        return Err(MakeFeedError::PreviousNewer { previous: previous.version,
                                                  version:  version.clone(), });
    }
    Ok(previous.advisories)
}

fn add_advisory(advisories: &mut Vec<Advisory>, advisory: &Advisory, version: &Version)
                -> Result<(), MakeFeedError> {
    // An advisory this release doesn't fix would flag its own offer as the
    // security fix.
    if advisory.fixed_in > *version {
        return Err(MakeFeedError::AdvisoryNotFixed { id:       advisory.id.clone(),
                                                     fixed_in: advisory.fixed_in.clone(),
                                                     version:  version.clone(), });
    }
    match advisories.iter().find(|known| known.id == advisory.id) {
        // Already published: re-running with the same input is harmless.
        Some(known) if known.fixed_in == advisory.fixed_in => Ok(()),
        Some(known) => Err(MakeFeedError::ConflictingAdvisory { id:       advisory.id.clone(),
                                                                known:    known.fixed_in.clone(),
                                                                fixed_in: advisory.fixed_in.clone(), }),
        None => {
            advisories.push(advisory.clone());
            Ok(())
        }
    }
}

fn platforms(version: &Version, files: &[ArtifactFile])
             -> Result<std::collections::BTreeMap<String, Artifact>, MakeFeedError> {
    if files.is_empty() {
        return Err(MakeFeedError::NoArtifacts);
    }
    let mut platforms = std::collections::BTreeMap::new();
    for file in files {
        if !PLATFORM_KEYS.contains(&file.platform.as_str()) {
            return Err(MakeFeedError::UnknownPlatform(file.platform.clone()));
        }
        if platforms.contains_key(&file.platform) {
            return Err(MakeFeedError::DuplicatePlatform(file.platform.clone()));
        }
        platforms.insert(file.platform.clone(), artifact(version, file)?);
    }
    Ok(platforms)
}

fn artifact(version: &Version, file: &ArtifactFile) -> Result<Artifact, MakeFeedError> {
    let name = file.path
                   .file_name()
                   .and_then(|name| name.to_str())
                   .filter(|name| is_asset_name(name))
                   .ok_or_else(|| MakeFeedError::AssetName(file.path.clone()))?;
    let (size, sha256) =
        digest(file).map_err(|source| MakeFeedError::Artifact { path: file.path.clone(),
                                                                source })?;
    if size == 0 {
        return Err(MakeFeedError::EmptyArtifact(file.path.clone()));
    }
    if size > MAX_ARTIFACT_BYTES {
        return Err(MakeFeedError::ArtifactTooLarge { path:  file.path.clone(),
                                                     limit: MAX_ARTIFACT_BYTES, });
    }
    Ok(Artifact { url: format!("{RELEASES_URL}{RELEASE_ASSETS_PATH}v{version}/{name}"),
                  size,
                  sha256 })
}

/// A name that goes into a URL path as it is: GitHub keeps asset names like
/// `Knot_1.48.0_aarch64.app.tar.gz` unchanged, and anything needing
/// escaping is refused rather than escaped.
fn is_asset_name(name: &str) -> bool {
    !name.starts_with('.')
    && name.chars()
           .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// The file's size and SHA-256, reading at most one byte past
/// [`MAX_ARTIFACT_BYTES`] so an oversize file is caught without hashing it
/// whole.
fn digest(file: &ArtifactFile) -> io::Result<(u64, [u8; 32])> {
    let mut reader = File::open(&file.path)?.take(MAX_ARTIFACT_BYTES + 1);
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; CHUNK];
    let mut size = 0u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size += read as u64;
    }
    Ok((size, hasher.finalize().into()))
}

#[cfg(test)]
#[path = "make_feed/tests.rs"]
mod tests;
