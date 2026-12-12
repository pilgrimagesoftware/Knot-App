//! One check of the release feed: fetch the manifest and its signature,
//! verify, parse, decide (design D2, D3, D5).

use semver::Version;
use time::OffsetDateTime;

use crate::consts::{
    FEED_SIGNATURE_URL, FEED_STALE_AFTER, FEED_URL, MAX_MANIFEST_BYTES, MAX_SIGNATURE_BYTES,
};
use crate::decision::{Decision, decide};
use crate::error::{NetworkError, Result, UpdateError};
use crate::keys::TrustedKeys;
use crate::manifest::{Artifact, Manifest};
use crate::platform;
use crate::transport::{Transport, read_capped};

/// Where the manifest and its signature are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedUrls {
    pub manifest:  String,
    pub signature: String,
}

impl Default for FeedUrls {
    /// The release feed, [`FEED_URL`].
    fn default() -> Self {
        Self { manifest:  FEED_URL.to_owned(),
               signature: FEED_SIGNATURE_URL.to_owned(), }
    }
}

/// The result of a check that didn't fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    /// Nothing to verify against or nothing published. Not an error: a
    /// scheduled check logs it at info level, an on-demand one says so.
    NotPublished(NotPublished),
    Checked(Box<Checked>),
}

/// Why there is no update information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotPublished {
    /// This build has no public key (tasks.md 0.1), so no request is made.
    NoKeys,
    /// The latest release has no `latest.json` (HTTP 404).
    NoFeed,
}

/// A verified manifest and what it means for the running version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub manifest: Manifest,
    /// The running platform's download.
    pub artifact: Artifact,
    pub decision: Decision,
    /// `pub_date` is older than [`FEED_STALE_AFTER`]: log a warning naming
    /// the date, since a frozen feed still verifies.
    pub stale:    bool,
    /// The manifest and signature exactly as verified, so the replace
    /// helper can verify them again itself (D6 step 6).
    pub signed:   SignedFeed,
}

/// A manifest's bytes and its `.minisig` text, as fetched and verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedFeed {
    pub manifest:  Vec<u8>,
    pub signature: String,
}

/// The release feed, read through `T`.
#[derive(Debug, Clone)]
pub struct Feed<T> {
    transport: T,
    keys:      TrustedKeys,
    urls:      FeedUrls,
    platform:  Option<&'static str>,
}

impl<T: Transport> Feed<T> {
    /// The release feed for this build's platform.
    pub fn new(transport: T, keys: TrustedKeys) -> Self {
        Self { transport,
               keys,
               urls: FeedUrls::default(),
               platform: platform::current() }
    }

    /// Reads from `urls` instead of the release feed.
    #[must_use]
    pub fn with_urls(mut self, urls: FeedUrls) -> Self {
        self.urls = urls;
        self
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Checks the feed.
    ///
    /// Nothing in the manifest is parsed before its signature verifies
    /// (`app-updates`: "Only a verified manifest is trusted").
    ///
    /// # Errors
    ///
    /// A network failure, an oversize feed, a missing or failing signature,
    /// an unreadable manifest, or no artifact for this platform: every one a
    /// failed check.
    pub fn check(&self, running: &Version, now: OffsetDateTime) -> Result<CheckOutcome> {
        if self.keys.is_empty() {
            return Ok(CheckOutcome::NotPublished(NotPublished::NoKeys));
        }
        let Some(manifest) = self.fetch(&self.urls.manifest, MAX_MANIFEST_BYTES)?
        else {
            return Ok(CheckOutcome::NotPublished(NotPublished::NoFeed));
        };
        let signature = self.fetch(&self.urls.signature, MAX_SIGNATURE_BYTES)?
                            .ok_or(UpdateError::MissingSignature)?;
        let signature = String::from_utf8(signature).map_err(|_| UpdateError::BadSignature)?;
        self.keys.verify(&manifest, &signature)?;

        let signed = SignedFeed { manifest,
                                  signature };
        let manifest = Manifest::parse(&signed.manifest)?;
        let artifact = self.artifact(&manifest)?.clone();
        let decision = decide(running, &manifest);
        let stale = now - manifest.pub_date > FEED_STALE_AFTER;
        Ok(CheckOutcome::Checked(Box::new(Checked { manifest,
                                                    artifact,
                                                    decision,
                                                    stale,
                                                    signed })))
    }

    fn artifact<'m>(&self, manifest: &'m Manifest) -> Result<&'m Artifact> {
        let Some(platform) = self.platform
        else {
            let platform = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
            return Err(UpdateError::NoArtifactForPlatform { platform });
        };
        manifest.artifact_for(platform)
    }

    /// Reads `url` up to `cap` bytes; `None` on 404.
    fn fetch(&self, url: &str, cap: u64) -> Result<Option<Vec<u8>>> {
        let Some(body) = self.transport.open(url)?
        else {
            return Ok(None);
        };
        let bytes =
            read_capped(body, cap).map_err(|error| NetworkError::Transport(error.to_string()))?;
        bytes.map(Some)
             .ok_or(UpdateError::FeedTooLarge { limit: cap })
    }

    #[cfg(test)]
    fn for_platform(mut self, platform: Option<&'static str>) -> Self {
        self.platform = platform;
        self
    }
}

#[cfg(test)]
#[path = "feed/tests.rs"]
mod tests;
