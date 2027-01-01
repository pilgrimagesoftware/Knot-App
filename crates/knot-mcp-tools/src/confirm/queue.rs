//! Carrying a confirmation request to the UI and its answer back.

use std::sync::Arc;

use parking_lot::Mutex;
use tokio::sync::oneshot;

use super::ConfirmationRequest;

/// A request waiting for the user, and where its answer goes.
pub struct PendingConfirmation {
    pub request: ConfirmationRequest,
    answer:      oneshot::Sender<bool>,
}

impl PendingConfirmation {
    /// A request and the receiver its answer arrives on - what
    /// [`await_confirmation`] queues, and what a UI test plants.
    pub fn new(request: ConfirmationRequest) -> (Self, oneshot::Receiver<bool>) {
        let (answer, answered) = oneshot::channel();
        (Self { request, answer }, answered)
    }

    /// Whether the call that asked has stopped waiting: the client cancelled
    /// it or went away. An answer now would
    /// reach nobody, so the request must not be shown as if it could.
    pub fn is_abandoned(&self) -> bool {
        self.answer.is_closed()
    }

    /// Answers the request. Dropping it unanswered counts as a denial.
    pub fn answer(self, confirmed: bool) {
        // The tool call may have been cancelled; then nobody is waiting.
        let _ = self.answer.send(confirmed);
    }
}

/// Requests for the UI to drain and show, one dialog each. Pushed from the
/// MCP server's thread; drained by whichever window repaints first, as the
/// activation queue is.
pub type ConfirmationQueue = Arc<Mutex<Vec<PendingConfirmation>>>;

/// Whether the user confirms `request`: queued on `queue`, then awaited for
/// as long as the user takes.
///
/// `false` when there is no queue - no UI to ask, so nothing that needs
/// asking may happen - when the user denies, and when the dialog is dropped
/// unanswered. Holds no lock while it waits.
///
/// There is no timeout. A caller that gives up drops this future, and the
/// UI's drain removes the abandoned request.
pub async fn await_confirmation(queue: Option<&ConfirmationQueue>, request: ConfirmationRequest)
                                -> bool {
    let Some(queue) = queue
    else {
        return false;
    };
    let (pending, answered) = PendingConfirmation::new(request);
    queue.lock().push(pending);
    matches!(answered.await, Ok(true))
}
