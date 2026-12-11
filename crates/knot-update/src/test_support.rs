//! Fixtures shared by the unit tests: a manifest signed with a test key
//! (`tests/fixtures/generate.py`). Never release keys.

pub(crate) const MANIFEST: &[u8] = include_bytes!("../tests/fixtures/latest.json");
pub(crate) const SIGNATURE: &str = include_str!("../tests/fixtures/latest.json.minisig");
pub(crate) const TEST_KEY: &str = include_str!("../tests/fixtures/test-key.pub").trim_ascii_end();
pub(crate) const OTHER_KEY: &str = include_str!("../tests/fixtures/other-key.pub").trim_ascii_end();

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::error::Result;
use crate::transport::{Body, Transport};

pub(crate) const MANIFEST_URL: &str = "https://feed.test/latest.json";
pub(crate) const SIGNATURE_URL: &str = "https://feed.test/latest.json.minisig";

enum Route {
    Bytes(Vec<u8>),
    /// A body that never ends: a reader that buffers it whole hangs.
    Endless,
}

/// Serves fixed bodies from memory; any other URL is a 404.
#[derive(Default)]
pub(crate) struct FakeTransport {
    routes:   HashMap<String, Route>,
    requests: AtomicUsize,
}

impl FakeTransport {
    /// The fixture manifest and its signature at the test URLs.
    pub(crate) fn signed_fixture() -> Self {
        Self::default().with(MANIFEST_URL, MANIFEST)
                       .with(SIGNATURE_URL, SIGNATURE.as_bytes())
    }

    pub(crate) fn with(mut self, url: &str, body: &[u8]) -> Self {
        self.routes
            .insert(url.to_owned(), Route::Bytes(body.to_vec()));
        self
    }

    pub(crate) fn endless(mut self, url: &str) -> Self {
        self.routes.insert(url.to_owned(), Route::Endless);
        self
    }

    pub(crate) fn without(mut self, url: &str) -> Self {
        self.routes.remove(url);
        self
    }

    pub(crate) fn requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }
}

impl Transport for FakeTransport {
    fn open(&self, url: &str) -> Result<Option<Body>> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        Ok(self.routes.get(url).map(|route| -> Body {
                                   match route {
                                       Route::Bytes(bytes) => Box::new(Cursor::new(bytes.clone())),
                                       Route::Endless => Box::new(std::io::repeat(b' ')),
                                   }
                               }))
    }
}
