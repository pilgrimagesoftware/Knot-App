//! The one place an envelope can leave from. Gating here rather than in
//! `before_send` covers errors, traces, logs and the SDK's own reports alike.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sentry::{ClientOptions, Envelope, Transport, TransportFactory, TransportOptions};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub(crate) fn set(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub(crate) fn is_open() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Wraps `inner`'s transport so it receives nothing while `open` is false.
pub(crate) struct Gated {
    pub(crate) inner: Arc<dyn TransportFactory>,
    pub(crate) open:  fn() -> bool,
}

impl TransportFactory for Gated {
    // Deprecated, and what the default transport factory implements.
    #[allow(deprecated)]
    fn create_transport(&self, options: &ClientOptions) -> Arc<dyn Transport> {
        self.wrap(self.inner.create_transport(options))
    }

    fn create_transport_with_options(&self, options: TransportOptions) -> Arc<dyn Transport> {
        self.wrap(self.inner.create_transport_with_options(options))
    }
}

impl Gated {
    fn wrap(&self, inner: Arc<dyn Transport>) -> Arc<dyn Transport> {
        Arc::new(GatedTransport { inner,
                                  open: self.open })
    }
}

struct GatedTransport {
    inner: Arc<dyn Transport>,
    open:  fn() -> bool,
}

impl Transport for GatedTransport {
    fn send_envelope(&self, envelope: Envelope) {
        if (self.open)() {
            self.inner.send_envelope(envelope);
        }
    }

    fn flush(&self, timeout: Duration) -> bool {
        self.inner.flush(timeout)
    }

    fn shutdown(&self, timeout: Duration) -> bool {
        self.inner.shutdown(timeout)
    }
}
