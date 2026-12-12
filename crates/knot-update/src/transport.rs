//! How the updater reaches the network, behind a trait so tests can serve
//! from memory.

use std::io::Read;

use crate::error::Result;

/// A response body, read as a stream.
pub type Body = Box<dyn Read + Send>;

/// Fetches a URL.
///
/// [`crate::HttpTransport`] is the real one. An implementation applies its
/// own scheme and redirect rules; size limits are the caller's, enforced
/// while reading.
pub trait Transport: Send + Sync {
    /// Opens `url` for reading. `Ok(None)` when the server answers 404:
    /// for the feed that means "nothing published", not a failure.
    ///
    /// # Errors
    ///
    /// [`crate::UpdateError::Network`] for a refused address, a failed
    /// connection, too many redirects, or a status other than 200 and 404.
    fn open(&self, url: &str) -> Result<Option<Body>>;
}

impl<T: Transport + ?Sized> Transport for &T {
    fn open(&self, url: &str) -> Result<Option<Body>> {
        (**self).open(url)
    }
}

/// Reads at most `cap` bytes. `Ok(None)` when the body is longer: only
/// `cap + 1` bytes are ever read, so an oversize body is never buffered
/// whole.
pub(crate) fn read_capped(body: impl Read, cap: u64) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    body.take(cap.saturating_add(1)).read_to_end(&mut bytes)?;
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    Ok((len <= cap).then_some(bytes))
}
