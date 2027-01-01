//! A tool call that never answers is dropped when the client cancels it or
//! goes away, so a confirmation nobody waits for leaves Knot's queue.

use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::{mpsc, oneshot};

use super::*;

/// Never answers. Hands the test a receiver that resolves once the call's
/// future is dropped.
struct Stuck {
    started: mpsc::UnboundedSender<()>,
    held:    Mutex<Option<oneshot::Sender<()>>>,
}

#[async_trait]
impl ToolCatalog for Stuck {
    fn list(&self) -> Vec<ToolDefinition> {
        Vec::new()
    }

    async fn call(&self, _name: &str, _arguments: Value) -> ToolCallResult {
        let _held = self.held.lock().take();
        self.started.send(()).ok();
        std::future::pending().await
    }
}

fn stuck() -> (Arc<Stuck>, mpsc::UnboundedReceiver<()>, oneshot::Receiver<()>) {
    let (started, starts) = mpsc::unbounded_channel();
    let (held, dropped) = oneshot::channel();
    let catalog = Stuck { started,
                          held: Mutex::new(Some(held)) };
    (Arc::new(catalog), starts, dropped)
}

fn call(base: &str) -> reqwest::RequestBuilder {
    support::client().post(format!("{base}/mcp"))
                     .json(&json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call",
                                    "params": { "name": "stuck", "arguments": {} } }))
}

/// Fails a test instead of hanging it.
fn within<F: std::future::Future>(future: F) -> tokio::time::Timeout<F> {
    tokio::time::timeout(Duration::from_secs(10), future)
}

#[tokio::test]
async fn notifications_cancelled_drops_the_call() {
    let (catalog, mut starts, dropped) = stuck();
    let (mut server, base) = start_server(catalog).await;
    let pending = tokio::spawn(call(&base).send());
    within(starts.recv()).await.unwrap();

    support::client().post(format!("{base}/mcp"))
                     .json(&json!({ "jsonrpc": "2.0", "method": "notifications/cancelled",
                                    "params": { "requestId": 7 } }))
                     .send()
                     .await
                     .unwrap();

    assert!(within(dropped).await.unwrap().is_err(),
            "the sender was dropped");
    assert_eq!(within(pending).await.unwrap().unwrap().unwrap().status(),
               202);
    server.stop();
}

#[tokio::test]
async fn a_disconnected_client_drops_the_call() {
    let (catalog, mut starts, dropped) = stuck();
    let (mut server, base) = start_server(catalog).await;
    let pending = tokio::spawn(call(&base).send());
    within(starts.recv()).await.unwrap();

    pending.abort();

    assert!(within(dropped).await.unwrap().is_err(),
            "the sender was dropped");
    server.stop();
}
