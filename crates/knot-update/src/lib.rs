//! Knot's in-app updater core: reads the release feed, verifies it, decides
//! whether a newer release is on offer, and downloads its artifact.
//!
//! Contract: `openspec/changes/in-app-updater/` (specs `app-updates` and
//! `release-update-feed`, design D1-D6 and D11).
//!
//! The trust chain is one minisign signature over the whole manifest
//! ([`TrustedKeys`]). The manifest pins every artifact's size and SHA-256,
//! so a verified manifest covers everything Knot will run. Nothing in a
//! manifest is parsed before its signature verifies.
//!
//! Runtime-agnostic and synchronous: every call blocks, so run it on a
//! background executor. The crate writes no log of its own: what a caller
//! should log comes back as data ([`Rejected`], [`Checked::stale`]).
//!
//! The macOS install's file work is [`install`]; the UI, and the decision
//! to install, live in `crates/knot`.

pub mod consts;
pub mod decision;
pub mod download;
pub mod error;
pub mod feed;
pub mod http;
#[cfg(unix)]
pub mod install;
pub mod keys;
pub mod make_feed;
pub mod manifest;
pub mod platform;
pub mod transport;

#[cfg(test)]
mod test_support;

pub use decision::{Decision, Offer, decide};
pub use download::download;
pub use error::{NetworkError, Result, UpdateError};
pub use feed::{CheckOutcome, Checked, Feed, FeedUrls, NotPublished, SignedFeed};
pub use http::HttpTransport;
pub use keys::TrustedKeys;
pub use manifest::{Advisory, AdvisoryId, Artifact, Manifest, Rejected};
pub use semver::Version;
pub use transport::Transport;
