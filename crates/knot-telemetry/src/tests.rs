use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sentry::protocol::{Event, Exception, Frame, Stacktrace};
use sentry::{ClientOptions, Envelope, Transport, TransportFactory};

use crate::gate::Gated;
use crate::init::pick_dsn;
use crate::scrub;

static SENT: AtomicUsize = AtomicUsize::new(0);

struct Recording;

impl Transport for Recording {
    fn send_envelope(&self, _: Envelope) {
        SENT.fetch_add(1, Ordering::SeqCst);
    }
}

impl TransportFactory for Recording {
    #[allow(deprecated)]
    fn create_transport(&self, _: &ClientOptions) -> Arc<dyn Transport> {
        Arc::new(Self)
    }
}

#[test]
#[allow(deprecated)]
fn nothing_reaches_the_transport_while_the_gate_is_closed() {
    let transport = |open: fn() -> bool| {
        Gated { inner: Arc::new(Recording),
                open }.create_transport(&ClientOptions::new())
    };

    transport(|| false).send_envelope(Envelope::new());
    assert_eq!(SENT.load(Ordering::SeqCst), 0);

    transport(|| true).send_envelope(Envelope::new());
    assert_eq!(SENT.load(Ordering::SeqCst), 1);
}

#[test]
fn paths_addresses_and_credentials_are_replaced() {
    for (input, expected) in [("open /Users/someone/code failed", "open [path] failed"),
                              ("mail someone@example.com now", "mail [address] now"),
                              ("token knot_a_abc123", "token [secret]"),
                              ("Authorization: Bearer abc", "Authorization: Bearer [secret]"),
                              ("id 0f8fad5b-d9cb-469f-a165-70867728950e", "id [secret]"),
                              ("Sentry test error 1798825000", "Sentry test error 1798825000")]
    {
        assert_eq!(scrub::text(input), expected, "{input}");
    }
}

#[test]
fn an_event_loses_the_panic_message_host_and_file_paths() {
    let frame = Frame { abs_path: Some("/Users/someone/src/lib.rs".into()),
                        filename: Some("/Users/someone/src/lib.rs".into()),
                        ..Default::default() };
    let mut event = Event { server_name: Some("someones-mac".into()),
                            ..Default::default() };
    event.exception
         .values
         .push(Exception { ty: "panic".into(),
                           value: Some("byte index 5 is inside `what the user typed`".into()),
                           stacktrace: Some(Stacktrace { frames: vec![frame],
                                                         ..Default::default() }),
                           ..Default::default() });

    let sent = serde_json::to_string(&scrub::event(event)).expect("serializes");

    for private in ["someone", "what the user typed"] {
        assert!(!sent.contains(private), "{private} in {sent}");
    }
}

#[test]
fn the_environment_cannot_redirect_a_build() {
    const BUILT: &str = "https://built@example.invalid/1";
    const THEIRS: &str = "https://theirs@example.invalid/2";
    let pick = |built, environment, debug| {
        pick_dsn(built, environment, debug).map(|dsn| dsn.public_key().to_owned())
    };

    for debug in [true, false] {
        assert_eq!(pick(Some(BUILT), Some(THEIRS), debug).as_deref(),
                   Some("built"));
    }
    // An unset CI variable compiles in as an empty string.
    assert_eq!(pick(Some(""), Some(THEIRS), false), None);
    assert_eq!(pick(None, Some(THEIRS), false), None);
    assert_eq!(pick(None, Some(THEIRS), true).as_deref(), Some("theirs"));
}
