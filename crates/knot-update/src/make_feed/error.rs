//! Why `make-feed` refused to write a manifest. Every variant stops the
//! release job: a feed that is wrong is worse than a late one.

use std::path::PathBuf;

use semver::Version;
use thiserror::Error;

use crate::error::UpdateError;
use crate::manifest::{AdvisoryId, Rejected};

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum MakeFeedError {
    /// The command line didn't parse; the message ends with the usage.
    #[error("{0}")]
    Usage(String),

    /// A built-in public key doesn't parse; a unit test catches this first.
    #[error("the built-in update keys are invalid: {0}")]
    Keys(#[source] UpdateError),

    #[error("can't read {}: {source}", path.display())]
    Read {
        path:   PathBuf,
        source: std::io::Error,
    },

    #[error("can't write {}: {source}", path.display())]
    Write {
        path:   PathBuf,
        source: std::io::Error,
    },

    /// The previous manifest isn't signed by a built-in key.
    #[error("the previous manifest was refused: {0}")]
    PreviousSignature(#[source] UpdateError),

    #[error("the previous manifest doesn't parse: {0}")]
    PreviousManifest(#[source] UpdateError),

    /// The previous manifest has entries the parser drops; carrying the
    /// rest would lose them without a word.
    #[error("the previous manifest has entries Knot ignores: {}", list(.0))]
    PreviousRejected(Vec<Rejected>),

    #[error("the previous manifest is for {previous}, newer than {version}")]
    PreviousNewer {
        previous: Version,
        version:  Version,
    },

    #[error("advisory {id} is fixed in {fixed_in}, which is newer than this release ({version})")]
    AdvisoryNotFixed {
        id:       AdvisoryId,
        fixed_in: Version,
        version:  Version,
    },

    #[error("advisory {id} is already published as fixed in {known}, not {fixed_in}")]
    ConflictingAdvisory {
        id:       AdvisoryId,
        known:    Version,
        fixed_in: Version,
    },

    #[error("release notes URL {0:?} is not one of the repository's release pages")]
    NotesUrl(String),

    #[error("no artifact given")]
    NoArtifacts,

    #[error("unknown platform {0:?}")]
    UnknownPlatform(String),

    #[error("platform {0:?} given twice")]
    DuplicatePlatform(String),

    /// The file name has characters a release asset URL would need escaped.
    #[error("{} can't be used as a release asset name", .0.display())]
    AssetName(PathBuf),

    #[error("can't read artifact {}: {source}", path.display())]
    Artifact {
        path:   PathBuf,
        source: std::io::Error,
    },

    #[error("artifact {} is empty", .0.display())]
    EmptyArtifact(PathBuf),

    #[error("artifact {} is larger than {limit} bytes", path.display())]
    ArtifactTooLarge { path: PathBuf, limit: u64 },

    /// The written manifest doesn't parse, for instance because it's over
    /// the size Knot reads.
    #[error("the manifest written doesn't parse: {0}")]
    Output(#[source] UpdateError),

    /// The written manifest parses to something other than what was built.
    #[error("the manifest written doesn't read back as built")]
    RoundTrip,
}

fn list(rejected: &[Rejected]) -> String {
    rejected.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
}
