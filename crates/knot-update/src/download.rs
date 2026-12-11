//! Downloads an artifact and checks it against the signed manifest
//! (`app-updates`: "The downloaded artifact must match the signed
//! manifest").

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::{NetworkError, Result, UpdateError};
use crate::manifest::Artifact;
use crate::transport::Transport;

/// The read buffer. Large enough that a 60 MiB archive is a few thousand
/// reads, small enough to stay off the heap's large-allocation path.
const CHUNK: usize = 64 * 1024;

/// Streams `artifact` into a new file at `dest`, hashing as it writes.
///
/// `dest` must not exist: it is created exclusively and never followed if
/// it is a symlink. At most `artifact.size + 1` bytes are read. On any
/// failure after `dest` is created, including a size or digest mismatch,
/// `dest` is deleted, so nothing unverified is left behind.
///
/// # Errors
///
/// [`UpdateError::Io`] if `dest` exists or can't be written;
/// [`UpdateError::Network`] if the download fails (a 404 included);
/// [`UpdateError::SizeMismatch`] or [`UpdateError::DigestMismatch`] if it
/// doesn't match the manifest.
pub fn download(transport: &impl Transport, artifact: &Artifact, dest: &Path) -> Result<()> {
    let body = transport.open(&artifact.url)?
                        .ok_or(NetworkError::Status(404))?;
    let file = OpenOptions::new().write(true).create_new(true).open(dest)?;
    let outcome = copy_verified(body, file, artifact);
    if outcome.is_err() {
        // Best effort: the error being reported is the one that matters, and
        // a file that can't be removed was at least never verified.
        std::fs::remove_file(dest).ok();
    }
    outcome
}

fn copy_verified(body: impl Read, mut file: File, artifact: &Artifact) -> Result<()> {
    let mut body = body.take(artifact.size.saturating_add(1));
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; CHUNK];
    let mut received: u64 = 0;
    loop {
        let read = match body.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(NetworkError::Transport(error.to_string()).into()),
        };
        received = received.saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        if received > artifact.size {
            return Err(UpdateError::SizeMismatch { expected: artifact.size, });
        }
        let chunk = &buffer[..read];
        hasher.update(chunk);
        file.write_all(chunk)?;
    }
    if received != artifact.size {
        return Err(UpdateError::SizeMismatch { expected: artifact.size, });
    }
    if hasher.finalize().as_slice() != artifact.sha256 {
        return Err(UpdateError::DigestMismatch);
    }
    file.sync_all()?;
    Ok(())
}

#[cfg(test)]
#[path = "download/tests.rs"]
mod tests;
