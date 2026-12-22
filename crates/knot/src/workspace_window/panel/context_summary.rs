//! What the pane hands `panel_view` to open and close a context summary
//! (#610).
//!
//! Reaches the session through its slot, as the pane's other conversation
//! controls do: the slot is what outlives a reconnect.

use std::sync::Arc;

use parking_lot::Mutex;

use crate::panel_session::PanelSessionSlot;
use crate::workspace_window::WorkspaceWindow;

impl WorkspaceWindow {
    /// The context summary control's action for `slot`'s conversation: opens
    /// or closes the summary at a message index.
    pub(super) fn context_summary_toggle(slot: Arc<Mutex<PanelSessionSlot>>)
                                         -> impl Fn(usize) + 'static {
        move |index| {
            if let PanelSessionSlot::Ready(handle) = &*slot.lock() {
                handle.toggle_context_summary(index);
            }
        }
    }
}
