//! The signed record kept in the staging folder, and the one unpack that
//! trusts it (D6 steps 3 and 6).
//!
//! `prepare` keeps the verified `latest.json`, its `.minisig` and the
//! archive. The replace helper verifies that signature again against the
//! built-in keys, takes the artifact's size and SHA-256 from it, and
//! unpacks the archive itself into a folder it has just created, hashing
//! every byte it reads. A bundle that is merely present in the staging
//! folder is never what gets swapped in, so the helper can't be used to
//! install anything a release key didn't sign.

use std::ffi::OsStr;
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use semver::Version;

use super::unpack::unpack_from;
use crate::consts::{
    MAX_MANIFEST_BYTES, MAX_SIGNATURE_BYTES, STAGED_ARCHIVE, STAGED_MANIFEST, STAGED_SIGNATURE,
    UNPACKED_DIR,
};
use crate::download::Verifying;
use crate::error::{Result, UpdateError};
use crate::feed::SignedFeed;
use crate::keys::TrustedKeys;
use crate::manifest::{Artifact, Manifest};
use crate::transport::read_capped;

/// Writes `signed` into `staging`, beside where the archive goes. Both
/// files are new: anything already there is an error.
///
/// # Errors
///
/// [`UpdateError::Io`] if a file exists or can't be written.
pub(crate) fn keep(staging: &Path, signed: &SignedFeed) -> Result<()> {
    for (name, bytes) in [(STAGED_MANIFEST, signed.manifest.as_slice()),
                          (STAGED_SIGNATURE, signed.signature.as_bytes())]
    {
        let mut file = OpenOptions::new().write(true)
                                         .create_new(true)
                                         .mode(0o600)
                                         .open(staging.join(name))?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    Ok(())
}

/// The `platform` artifact of the manifest kept in `staging`, once its
/// signature verifies against `keys` and it promises `version`.
///
/// # Errors
///
/// [`UpdateError::BadStaging`] if the manifest or signature is missing;
/// what [`TrustedKeys::verify`] or [`Manifest::parse`] reports;
/// [`UpdateError::BundleMismatch`] if the manifest is for another version;
/// [`UpdateError::NoArtifactForPlatform`].
pub(crate) fn artifact(staging: &Path, keys: &TrustedKeys, version: &Version,
                       platform: Option<&str>)
                       -> Result<Artifact> {
    let manifest = read(staging, STAGED_MANIFEST, MAX_MANIFEST_BYTES)?;
    let signature = read(staging, STAGED_SIGNATURE, MAX_SIGNATURE_BYTES)?;
    let signature = String::from_utf8(signature).map_err(|_| UpdateError::BadSignature)?;
    keys.verify(&manifest, &signature)?;
    let manifest = Manifest::parse(&manifest)?;
    if manifest.version != *version {
        return Err(UpdateError::BundleMismatch(format!("the signed manifest is for {}, not \
                                                        {version}",
                                                       manifest.version)));
    }
    let Some(platform) = platform
    else {
        let platform = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        return Err(UpdateError::NoArtifactForPlatform { platform });
    };
    manifest.artifact_for(platform).cloned()
}

/// Unpacks the archive in `staging` into a new `unpacked` folder there, and
/// returns the bundle's path in it, only if the archive is exactly
/// `artifact`.
///
/// The folder is created here, mode 0700, and anything already at its path
/// is refused. The archive is hashed as it's unpacked, so the bytes checked
/// are the bytes written.
///
/// # Errors
///
/// [`UpdateError::BadStaging`] if the archive is missing or the folder
/// exists; [`UpdateError::SizeMismatch`] or [`UpdateError::DigestMismatch`]
/// if the archive isn't `artifact` (reported ahead of any unpack error);
/// what [`unpack_from`] reports.
pub(crate) fn unpack_verified(staging: &Path, bundle: &OsStr, artifact: &Artifact)
                              -> Result<PathBuf> {
    let archive = open(staging, STAGED_ARCHIVE)?;
    let dest = staging.join(UNPACKED_DIR);
    DirBuilder::new().mode(0o700)
                     .create(&dest)
                     .map_err(|error| match error.kind() {
                         io::ErrorKind::AlreadyExists => {
                             refuse(staging, "it already holds an unpacked update")
                         }
                         _ => error.into(),
                     })?;
    let mut archive = Verifying::new(archive, artifact);
    let unpacked = unpack_from(&mut archive, &dest, bundle);
    // A tampered archive is reported as such, whatever it did to the
    // unpack.
    archive.finish()?;
    unpacked
}

/// `staging/name`, never through a link.
fn open(staging: &Path, name: &str) -> Result<File> {
    OpenOptions::new().read(true)
                      .custom_flags(libc::O_NOFOLLOW)
                      .open(staging.join(name))
                      .map_err(|_| {
                          refuse(staging, match name {
                              STAGED_ARCHIVE => "it holds no archive",
                              _ => "it holds no signed manifest",
                          })
                      })
}

fn read(staging: &Path, name: &str, cap: u64) -> Result<Vec<u8>> {
    read_capped(open(staging, name)?, cap)?.ok_or(UpdateError::FeedTooLarge { limit: cap })
}

fn refuse(staging: &Path, reason: &'static str) -> UpdateError {
    UpdateError::BadStaging { path: staging.to_owned(),
                              reason }
}
