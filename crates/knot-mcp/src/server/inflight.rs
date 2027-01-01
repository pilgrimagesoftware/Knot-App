//! Tool calls still running, so a `notifications/cancelled` can stop one. A
//! call waiting on the user has no time limit of its own, and a client that
//! gives up may keep the connection open.

use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

use parking_lot::Mutex;
use tokio::sync::Notify;

use crate::auth::Principal;
use crate::rpc::JsonRpcId;

/// Whose call: the credential, the session it named and the request id. A
/// cancellation reaches only a call made with the same three.
pub(super) type CallKey = (Principal, Option<String>, JsonRpcId);

#[derive(Clone, Default)]
pub(super) struct InFlight(Arc<Mutex<HashMap<CallKey, Arc<Notify>>>>);

impl InFlight {
    /// Runs `call` under `key`; `None` when it was cancelled first, which
    /// drops it.
    pub(super) async fn unless_cancelled<T>(&self, key: CallKey, call: impl Future<Output = T>)
                                            -> Option<T> {
        let cancel = Arc::new(Notify::new());
        self.0.lock().insert(key.clone(), Arc::clone(&cancel));
        // Also runs when the client disconnects and this future is dropped.
        let _entry = Entry { calls: self,
                             key,
                             cancel: Arc::clone(&cancel) };
        tokio::select! {
            result = call => Some(result),
            () = cancel.notified() => None,
        }
    }

    pub(super) fn cancel(&self, key: &CallKey) {
        if let Some(cancel) = self.0.lock().get(key) {
            cancel.notify_one();
        }
    }
}

struct Entry<'a> {
    calls:  &'a InFlight,
    key:    CallKey,
    cancel: Arc<Notify>,
}

impl Drop for Entry<'_> {
    fn drop(&mut self) {
        let mut calls = self.calls.0.lock();
        // A later call that reused the id keeps its own entry.
        if calls.get(&self.key)
                .is_some_and(|held| Arc::ptr_eq(held, &self.cancel))
        {
            calls.remove(&self.key);
        }
    }
}
