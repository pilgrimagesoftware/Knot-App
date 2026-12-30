//! The hold control on a finished response (#589): holds the agent while the
//! user reads, or releases it. It acts on the agent, not on the response, so
//! every response's control reads the same.

use std::rc::Rc;

use gpui_kit::App;
use gpui_kit::ClickEvent;
use gpui_kit::InteractiveElement;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;

/// Whether the agent is held, and what flips it.
#[derive(Clone)]
pub(crate) struct HoldControl {
    pub(crate) held:      bool,
    pub(crate) on_toggle: Rc<dyn Fn(&mut App)>,
}

/// Response `index`'s hold control.
pub(super) fn hold_button(index: usize, control: &HoldControl) -> Button {
    let (icon, label) = if control.held {
        (IconName::Play, "panel.release_agent")
    }
    else {
        (IconName::Hand, "panel.hold_agent")
    };
    let on_toggle = control.on_toggle.clone();
    let label = knot_core::l10n::t(label);
    Button::new(("panel-hold-response", index as u64)).icon(icon)
                                                      .tooltip(label.clone())
                                                      .accessibility_label(label)
                                                      .ghost()
                                                      .small()
                                                      .debug_selector(move || {
                                                          format!("panel-hold-response-{index}")
                                                      })
                                                      .on_click(move |_: &ClickEvent, _, cx| {
                                                          on_toggle(cx);
                                                      })
}
