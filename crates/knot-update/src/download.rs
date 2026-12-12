//! Downloads an artifact and checks it against the signed manifest
//! (`app-updates`: "The downloaded artifact must match the signed
//! manifest").

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Take, Write};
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
    let mut body = Verifying::new(body, artifact);
    let mut buffer = vec![0u8; CHUNK];
    loop {
        let read = match body.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(NetworkError::Transport(error.to_string()).into()),
        };
        if body.received > artifact.size {
            return Err(UpdateError::SizeMismatch { expected: artifact.size, });
        }
        file.write_all(&buffer[..read])?;
    }
    body.check()?;
    file.sync_all()?;
    Ok(())
}

/// A reader that hashes and counts what passes through it, stopping one
/// byte past the artifact's size, so the bytes a consumer read can be
/// checked against the signed manifest afterwards.
pub(crate) struct Verifying<R> {
    body:     Take<R>,
    hasher:   Sha256,
    received: u64,
    size:     u64,
    sha256:   [u8; 32],
}

impl<R: Read> Verifying<R> {
    pub(crate) fn new(body: R, artifact: &Artifact) -> Self {
        Self { body:     body.take(artifact.size.saturating_add(1)),
               hasher:   Sha256::new(),
               received: 0,
               size:     artifact.size,
               sha256:   artifact.sha256, }
    }

    /// Reads what the consumer left unread (`tar` stops at its end-of-archive
    /// blocks), then checks the whole body.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Io`] if the rest can't be read;
    /// [`UpdateError::SizeMismatch`] or [`UpdateError::DigestMismatch`].
    // Only the replace helper unpacks while hashing, and it is macOS-only.
    #[cfg(target_os = "macos")]
    pub(crate) fn finish(mut self) -> Result<()> {
        std::io::copy(&mut self, &mut std::io::sink())?;
        self.check()
    }

    fn check(self) -> Result<()> {
        if self.received != self.size {
            return Err(UpdateError::SizeMismatch { expected: self.size, });
        }
        if self.hasher.finalize().as_slice() != self.sha256 {
            return Err(UpdateError::DigestMismatch);
        }
        Ok(())
    }
}

impl<R: Read> Read for Verifying<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.body.read(buf)?;
        self.hasher.update(&buf[..read]);
        self.received = self.received
                            .saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        Ok(read)
    }
}

#[cfg(test)]
#[path = "download/tests.rs"]
mod tests;
