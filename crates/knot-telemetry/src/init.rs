//! Client and `tracing` setup, once per process.

use std::sync::Arc;

use sentry::integrations::tracing::{BreadcrumbLayer, ErrorLayer, LogLayer, SpanLayer};
use sentry::types::Dsn;
use sentry::{ClientInitGuard, ClientOptions};
use tracing::{Level, Metadata};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::layer::{Layer, SubscriberExt};

use crate::consts::{
    DEBUG_TRACE_RATE, DSN_ENV, OWN_TARGET_PREFIX, RELEASE_TRACE_RATE, SERVER_NAME,
};
use crate::{gate, scrub};

/// Keeps the client alive; dropping it flushes what is queued.
#[must_use]
pub struct Guard {
    _client: ClientInitGuard,
}

fn dsn() -> Option<Dsn> {
    pick_dsn(option_env!("SENTRY_DSN"),
             std::env::var(DSN_ENV).ok().as_deref(),
             cfg!(debug_assertions))
}

/// The compiled-in DSN, which nothing at run time can redirect: a user may
/// have `SENTRY_DSN` exported for their own project. A debug build with none
/// reads the environment.
pub(crate) fn pick_dsn(built_in: Option<&str>, environment: Option<&str>, debug: bool)
                       -> Option<Dsn> {
    let parse = |dsn: &str| dsn.trim().parse().ok();
    built_in.and_then(parse)
            .or_else(|| environment.filter(|_| debug).and_then(parse))
}

/// Whether this build knows where to report to. Without a DSN there is no
/// setting to offer.
#[must_use]
pub fn available() -> bool {
    dsn().is_some()
}

/// Applies the user's setting. Takes effect on the next envelope.
pub fn set_enabled(enabled: bool) {
    gate::set(enabled);
}

/// Sets reporting up, or does nothing without a DSN. Call before any thread
/// or runtime starts, so each inherits the client. Nothing is sent unless
/// `enabled`, now or by a later [`set_enabled`].
#[must_use]
pub fn init(enabled: bool) -> Option<Guard> {
    set_enabled(enabled);
    let mut options = options();
    options.dsn = Some(dsn()?);
    let client = sentry::init(options);
    let subscriber =
        tracing_subscriber::registry().with(SpanLayer::new().with_filter(filter_fn(own_info)))
                                      .with(LogLayer::new().with_filter(filter_fn(own_info)))
                                      .with(BreadcrumbLayer::new().with_filter(filter_fn(own_info)))
                                      .with(ErrorLayer::new().with_filter(filter_fn(own_error)));
    // Fails only if a subscriber is already installed, and Knot installs no
    // other.
    tracing::subscriber::set_global_default(subscriber).ok();
    Some(Guard { _client: client })
}

/// `info` and above from Knot's own crates.
fn own_info(metadata: &Metadata<'_>) -> bool {
    metadata.target().starts_with(OWN_TARGET_PREFIX) && *metadata.level() <= Level::INFO
}

fn own_error(metadata: &Metadata<'_>) -> bool {
    own_info(metadata) && *metadata.level() == Level::ERROR
}

fn options() -> ClientOptions {
    let (environment, traces) = if cfg!(debug_assertions) {
        ("development", DEBUG_TRACE_RATE)
    }
    else {
        ("production", RELEASE_TRACE_RATE)
    };
    // The gates on capture keep what happened while off from going out
    // later; the transport's is what guarantees nothing goes out at all.
    ClientOptions::new().release(concat!("knot@", env!("CARGO_PKG_VERSION")))
                        .environment(environment)
                        .traces_sample_rate(traces)
                        .server_name(SERVER_NAME)
                        .before_send(|event| gate::is_open().then(|| scrub::event(event)))
                        .before_breadcrumb(|crumb| {
                            gate::is_open().then(|| scrub::breadcrumb(crumb))
                        })
                        .before_send_log(|log| gate::is_open().then(|| scrub::log(log)))
                        .transport(gate::Gated { inner: Arc::new(
                            sentry::transports::DefaultTransportFactory,
                        ),
                                                 open:  gate::is_open, })
}
