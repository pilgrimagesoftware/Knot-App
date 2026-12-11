//! Whether a verified manifest offers an update, and whether it's a
//! security update (design D2, D5).

use std::cmp::Ordering;

use semver::Version;

use crate::manifest::{AdvisoryId, Manifest};

/// What a verified manifest means for the running version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// The manifest's version isn't strictly newer: equal, older (a replayed
    /// manifest), or equal in precedence.
    UpToDate,
    Available(Offer),
}

/// A newer release on offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version:  Version,
    /// The advisories this offer fixes for the running version: `fixed_in`
    /// is newer than the running version and no newer than the offer. An
    /// advisory fixed only in a later release doesn't make this offer a
    /// security update. Empty for an ordinary update.
    pub security: Vec<AdvisoryId>,
}

impl Offer {
    /// A security update is announced even when skipped, and can't be
    /// skipped (`app-updates`: "Security updates are flagged").
    #[must_use]
    pub fn is_security(&self) -> bool {
        !self.security.is_empty()
    }
}

/// Compares the manifest with the running version.
///
/// Uses semver *precedence*, which orders prereleases (1.47.0-rc.1 before
/// 1.47.0) and ignores build metadata. `Version`'s `Ord` doesn't ignore
/// build metadata, so `1.47.0+b` would otherwise read as newer than
/// `1.47.0+a`.
#[must_use]
pub fn decide(running: &Version, manifest: &Manifest) -> Decision {
    if manifest.version.cmp_precedence(running) != Ordering::Greater {
        return Decision::UpToDate;
    }
    let security = manifest.advisories
                           .iter()
                           .filter(|advisory| {
                               running.cmp_precedence(&advisory.fixed_in) == Ordering::Less
                               && advisory.fixed_in.cmp_precedence(&manifest.version)
                                  != Ordering::Greater
                           })
                           .map(|advisory| advisory.id.clone())
                           .collect();
    Decision::Available(Offer { version: manifest.version.clone(),
                                security })
}

#[cfg(test)]
#[path = "decision/tests.rs"]
mod tests;
