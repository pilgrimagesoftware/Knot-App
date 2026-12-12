//! The updater's failures: one variant per failure the UI words differently
//! (design D11).

use std::path::PathBuf;

use thiserror::Error;

pub type Result<T, E = UpdateError> = std::result::Result<T, E>;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum UpdateError {
    #[error("network: {0}")]
    Network(#[from] NetworkError),

    /// The feed, or its signature, is larger than this build reads.
    #[error("the update feed is larger than {limit} bytes")]
    FeedTooLarge { limit: u64 },

    /// A verified manifest this build can't read: a missing field, a bad
    /// version or digest.
    #[error("the update feed is malformed: {0}")]
    Malformed(String),

    /// A verified manifest in a newer format. Update by hand.
    #[error("the update feed uses schema {found}; this version of Knot reads up to {supported}. \
             Download the latest release by hand")]
    UnsupportedSchema { found: u64, supported: u64 },

    /// The manifest exists but its signature doesn't.
    #[error("the update feed has no signature")]
    MissingSignature,

    /// The signature doesn't verify, is malformed, or isn't SLH-DSA.
    #[error("the update feed's signature doesn't verify")]
    BadSignature,

    /// The signature was made by a key not built into this Knot.
    #[error("the update feed is signed by an unknown key")]
    UnknownKey,

    /// A built-in public key doesn't parse as a minisign SLH-DSA key.
    #[error("a built-in update key is invalid")]
    InvalidKey,

    #[error("the update has no download for {platform}")]
    NoArtifactForPlatform { platform: String },

    /// The download was shorter or longer than the manifest says.
    #[error("the download is not {expected} bytes")]
    SizeMismatch { expected: u64 },

    #[error("the download doesn't match the signed digest")]
    DigestMismatch,

    /// Knot can't write beside its own bundle, so it can't replace itself
    /// there. Nothing was downloaded.
    #[error("Knot can't replace itself in {path}: the folder isn't writable")]
    NotWritable { path: PathBuf },

    /// Something already exists at the staging path. It's refused rather
    /// than reused or followed: another process could have planted it.
    #[error("{path} already exists; remove it and try again")]
    StagingExists { path: PathBuf },

    /// The app archive has an entry Knot won't unpack: an absolute path,
    /// `..`, something outside the app bundle, or a link or special file.
    #[error("the update archive is unsafe or damaged: {0}")]
    BadArchive(String),

    /// The unpacked bundle isn't the one the manifest promised: a different
    /// bundle identifier or version.
    #[error("the downloaded app doesn't match: {0}")]
    BundleMismatch(String),

    /// The unpacked bundle's code signature doesn't verify, or its Team ID
    /// doesn't match the running copy's.
    #[error("the downloaded app's code signature was refused: {0}")]
    CodeSignature(String),

    /// The replace helper was given a staging folder it won't trust.
    #[error("refused the staged update at {path}: {reason}")]
    BadStaging {
        path:   PathBuf,
        reason: &'static str,
    },

    /// The fallback's second rename failed, and so did moving the old
    /// bundle back: there's no `Knot.app` until `previous` is renamed to it.
    #[error("installing the update failed ({error}), and so did putting the old copy back \
             ({rollback}); it's at {}: rename it to {}", previous.display(), running.display())]
    RollbackFailed {
        error:    std::io::Error,
        rollback: std::io::Error,
        previous: PathBuf,
        running:  PathBuf,
    },

    /// The quitting copy didn't exit in time, so nothing was replaced.
    #[error("Knot didn't quit in time; the update wasn't installed")]
    StillRunning,

    #[error("{0}")]
    Io(#[from] std::io::Error),
}

/// Why a request failed. All are worded as a network failure; the variant is
/// for the log and for tests.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum NetworkError {
    #[error("{0}")]
    Transport(String),

    #[error("HTTP status {0}")]
    Status(u16),

    /// A request or redirect hop that isn't HTTPS.
    #[error("refused a non-HTTPS address: {0}")]
    InsecureUrl(String),

    #[error("a redirect has no usable location")]
    BadRedirect,

    #[error("too many redirects")]
    TooManyRedirects,
}
