//! What a prompt's row needs for recall (#561): the control on the prompt
//! whose turn is running, and the note under one the user recalled.
//!
//! Which prompt can be recalled is the panel state's (`panel_state::recall`);
//! stopping the turn and filling the composer are the window's.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "Recalling a prompt".

use gpui_kit::ClickEvent;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::Styled;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::div;
use gpui_kit::px;
use gpui_kit::rgb;

use super::callbacks::RecallCallback;
use super::style::MUTED;

/// How faint a recalled prompt's bubble is drawn: still legible, since the
/// agent read it, but plainly not the prompt the conversation goes on from.
pub(super) const RECALLED_OPACITY: f32 = 0.55;

/// The recall control for the prompt at `index`.
pub(super) fn recall_button(index: usize, on_recall: RecallCallback) -> Button {
    Button::new(("panel-recall-prompt", index as u64))
        .icon(IconName::Undo2)
        .tooltip(knot_core::l10n::t("panel.recall_prompt"))
        .ghost()
        .small()
        .debug_selector(move || format!("panel-recall-prompt-{index}"))
        .on_click(move |_: &ClickEvent, window, cx| {
            on_recall(index, window, cx);
            window.refresh();
        })
}

/// The note under a recalled prompt, small and muted like its timestamp.
pub(super) fn recalled_note(index: usize) -> impl IntoElement {
    div().debug_selector(move || format!("panel-prompt-recalled-{index}"))
         .text_size(px(10.))
         .text_color(rgb(MUTED))
         .child(knot_core::l10n::t("panel.prompt_recalled"))
}
