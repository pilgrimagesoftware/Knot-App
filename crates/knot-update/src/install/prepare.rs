//! Stage, download, unpack and check an update (D6 steps 1-4), in the
//! order that keeps a refused install cheap: the folder is checked before
//! anything is downloaded.

use std::path::{Path, PathBuf};

use semver::Version;

use super::{Expected, Staging, check, staging, unpack};
use crate::download::download;
use crate::error::Result;
use crate::manifest::Artifact;
use crate::transport::Transport;

/// A verified bundle, staged beside the running one and ready for the
/// replace helper. The staging folder is no longer removed on drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub staging: PathBuf,
    pub version: Version,
}

/// Prepares `version`'s `artifact` to replace `running`.
///
/// Blocks on the network and on `codesign`: run it off the main thread.
///
/// # Errors
///
/// Whatever [`Staging::create`], [`download`], [`unpack`] or [`check`]
/// reports. Every failure removes the staging folder and leaves `running`
/// untouched.
pub fn prepare(transport: &impl Transport, artifact: &Artifact, running: &Path,
               version: &Version)
               -> Result<Prepared> {
    let staged = Staging::create(running, version)?;
    let (_, name) = staging::split(running)?;
    let expected = Expected::for_update(running, version.clone())?;
    let archive = staged.archive();
    download(transport, artifact, &archive)?;
    let bundle = unpack(&archive, staged.dir(), name)?;
    std::fs::remove_file(&archive)?;
    check(&bundle, &expected)?;
    Ok(Prepared { staging: staged.keep(),
                  version: version.clone(), })
}

#[cfg(test)]
mod tests;
