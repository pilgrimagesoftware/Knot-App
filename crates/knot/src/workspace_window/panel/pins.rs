//! The pin strip over an agent's conversation (#526): what the pane hands
//! `panel_view`'s strip and its rows to pin, unpin and jump through.
//!
//! Every closure reaches the session through its slot, as the pane's other
//! conversation controls do: the slot is what outlives a reconnect.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "Pinning messages".

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::Context;
use gpui_kit::component::ActiveTheme;
use parking_lot::Mutex;
use uuid::Uuid;

use crate::panel_session::PanelSessionSlot;
use crate::panel_state::PanelState;
use crate::panel_view;
use crate::workspace_window::WorkspaceWindow;

type Slot = Arc<Mutex<PanelSessionSlot>>;

impl WorkspaceWindow {
    /// The pin control's action for `slot`'s conversation: pins or unpins a
    /// message by its index.
    pub(super) fn pin_toggle(slot: Slot) -> impl Fn(usize) + 'static {
        move |index| {
            if let PanelSessionSlot::Ready(handle) = &*slot.lock() {
                handle.toggle_pin(index);
            }
        }
    }

    /// The strip over `id`'s conversation, or `None` with nothing pinned.
    /// Not while `state` is locked: this locks it.
    pub(super) fn render_panel_pins(&self, id: Uuid, state: &Arc<Mutex<PanelState>>,
                                    panel: &panel_view::PanelList, slot: Slot,
                                    cx: &Context<Self>)
                                    -> Option<gpui_kit::AnyElement> {
        let pins = state.lock().pinned_messages();
        let unpin_slot = Arc::clone(&slot);
        let theme = cx.theme();
        panel_view::render_pin_strip(panel_view::PinStrip {
            key: id.as_u128() as u64,
            pins,
            panel: panel.clone(),
            on_unpin: Rc::new(move |index| {
                if let PanelSessionSlot::Ready(handle) = &*unpin_slot.lock() {
                    handle.unpin(index);
                }
            }),
            stop_following: Rc::new(move || {
                if let PanelSessionSlot::Ready(handle) = &*slot.lock() {
                    handle.clear_tracking();
                }
            }),
            colors: panel_view::PinStripColors { muted:  theme.muted_foreground,
                                                 border: theme.border,
                                                 hover:  theme.secondary_hover, },
        })
    }
}

// Its window fixture is shared with the reply rendering tests.
#[cfg(test)]
pub(in crate::workspace_window::panel) mod tests;
