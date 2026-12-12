//! Stage, download, unpack and check an update (D6 steps 1-4), in the
//! order that keeps a refused install cheap: the folder is checked before
//! anything is downloaded.

use std::path::{Path, PathBuf};

use semver::Version;

use super::{Expected, Staging, check, signed, staging};
use crate::consts::UNPACKED_DIR;
use crate::download::download;
use crate::error::Result;
use crate::feed::Checked;
use crate::transport::Transport;

/// A verified update, staged beside the running bundle for the replace
/// helper: the signed manifest, its signature and the archive. The staging
/// folder is no longer removed on drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub staging: PathBuf,
    pub version: Version,
}

/// Prepares the release `checked` offers to replace `running`.
///
/// The archive is unpacked and its bundle checked here, so a release that
/// would be refused fails now rather than at restart; that copy is then
/// removed, since the replace helper unpacks its own (D6 step 6).
///
/// Blocks on the network and on `codesign`: run it off the main thread.
///
/// # Errors
///
/// Whatever [`Staging::create`], [`download`], the unpack or [`check`]
/// reports. Every failure removes the staging folder and leaves `running`
/// untouched.
pub fn prepare(transport: &impl Transport, checked: &Checked, running: &Path) -> Result<Prepared> {
    let version = &checked.manifest.version;
    let staged = Staging::create(running, version)?;
    let (_, name) = staging::split(running)?;
    let expected = Expected::for_update(running, version.clone())?;
    signed::keep(staged.dir(), &checked.signed)?;
    download(transport, &checked.artifact, &staged.archive())?;
    let bundle = signed::unpack_verified(staged.dir(), name, &checked.artifact)?;
    check(&bundle, &expected)?;
    std::fs::remove_dir_all(staged.dir().join(UNPACKED_DIR))?;
    Ok(Prepared { staging: staged.keep(),
                  version: version.clone(), })
}

#[cfg(test)]
mod tests;
