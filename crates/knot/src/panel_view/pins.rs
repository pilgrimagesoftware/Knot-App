//! What the conversation's rows need for pinned messages (#526): the pin
//! control on a prompt or a response, and the highlight a message gets when
//! the user jumps to it from the pin strip.
//!
//! The strip itself is `pin_strip`. Which messages are pinned is the panel
//! state's (`panel_state::pins`); what is kept here is the pane's own: whether
//! the strip is expanded, and which message was last jumped to.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "Pinning messages".

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::ClickEvent;
use gpui_kit::InteractiveElement;
use gpui_kit::ListOffset;
use gpui_kit::ListState;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::px;

use crate::consts::PIN_FLASH_DURATION;

/// The pin control for message `index`: pins it, or unpins it when `pinned`.
/// `kind` keys the button, so a prompt's and a response's stay distinct.
pub(super) fn pin_button(kind: &'static str, index: usize, pinned: bool,
                         on_toggle: Rc<dyn Fn(usize)>)
                         -> Button {
    let (icon, tooltip) = if pinned {
        (IconName::PinOff, "panel.unpin_message")
    }
    else {
        (IconName::Pin, "panel.pin_message")
    };
    Button::new((kind, index as u64)).icon(icon)
                                     .tooltip(knot_core::l10n::t(tooltip))
                                     .ghost()
                                     .small()
                                     .debug_selector(move || format!("{kind}-{index}"))
                                     .on_click(move |_: &ClickEvent, window, _| {
                                         on_toggle(index);
                                         window.refresh();
                                     })
}

/// The message last jumped to from the strip, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PinFlash {
    index:      usize,
    at:         Instant,
    /// Counts jumps, so a second jump to the same message restarts its
    /// highlight rather than continuing the first one's animation.
    generation: u64,
}

/// The pane's pin state: whether the strip is expanded, and the highlight.
/// Clones share it, as `PanelList`'s other fields are shared.
#[derive(Debug, Clone, Default)]
pub(crate) struct PinStripState {
    expanded: Rc<Cell<bool>>,
    flash:    Rc<Cell<Option<PinFlash>>>,
}

impl PinStripState {
    pub(crate) fn is_expanded(&self) -> bool {
        self.expanded.get()
    }

    pub(crate) fn toggle_expanded(&self) {
        self.expanded.set(!self.expanded.get());
    }

    /// Scrolls `list` to message `index` and highlights it.
    ///
    /// A message's index is also its row in the list: messages are the
    /// list's first rows (`super::rows`).
    pub(crate) fn reveal(&self, list: &ListState, index: usize) {
        list.scroll_to(ListOffset { item_ix:        index,
                                    offset_in_item: px(0.), });
        let generation = self.flash.get().map_or(0, |flash| flash.generation + 1);
        self.flash.set(Some(PinFlash { index,
                                       at: Instant::now(),
                                       generation }));
    }

    /// The message last revealed, whatever the time.
    #[cfg(test)]
    pub(crate) fn revealed(&self) -> Option<usize> {
        self.flash.get().map(|flash| flash.index)
    }

    /// The highlight message `index` should draw, keyed by its jump: `None`
    /// unless it is the message last jumped to and the highlight has not run
    /// its course. Checked against the clock rather than left to the
    /// animation, so a row scrolled away and back after the highlight ended
    /// does not start it again.
    pub(super) fn flash_for(&self, index: usize) -> Option<u64> {
        self.flash
            .get()
            .filter(|flash| flash.index == index && flash.at.elapsed() < PIN_FLASH_DURATION)
            .map(|flash| flash.generation)
    }
}
