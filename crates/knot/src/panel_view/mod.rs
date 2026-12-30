//! Renders `panel_state::PanelState` as a chat-like panel: streaming
//! messages, tool-call cards (icon by ACP `kind`, body from the call's
//! reported content, with a diff view for diff blocks), and an inline
//! permission prompt or question card. Sibling to `gpui_terminal::TerminalView`
//! (which renders a `Grid`) per design decision 5 - this renders a completely
//! different data model.
//!
//! `style` and `callbacks` are what a render is handed, `render` is the tree
//! itself, and `message`, `response_actions`, `rows`, `summary_row` and
//! `tool_call` are the pieces it puts together. `pins` and `pin_strip` draw
//! the messages the user pinned (#526), and `recall` a prompt's recall control
//! (#561), `hold` a response's hold control
//! (#589), and `context_summary` a compaction summary's collapsed
//! entry (#610). `copy_control` is the copy button the three share.
//! `panel_list` is the list a pane keeps
//! across frames, and `markdown_rows` the reply state that has to outlive a row
//! scrolling away.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`.

mod callbacks;
mod context_summary;
mod copy_control;
mod find;
mod find_text;
mod hold;
mod markdown_rows;
mod message;
mod panel_list;
mod permission_prompt;
mod pin_strip;
mod pins;
mod question_card;
mod recall;
mod render;
mod response_actions;
mod rows;
mod scroll;
mod shell_card;
mod style;
mod subagent_activity;
mod summary_row;
mod tool_call;

// What `workspace_window` reaches for: it drives the virtualized list through
// `rows`, builds a `PanelStyle` and `PanelCallbacks` per frame, and calls
// `render_panel` with them. Everything else here is internal to the module.
pub(crate) use callbacks::PanelCallbacks;
pub(crate) use find::{
    FindColors, FindHighlight, FindMatch, FindMode, FindQuery, PlainTexts, conversation_matches,
    searched_text as find_searched_text,
};
pub(crate) use hold::HoldControl;
pub(crate) use panel_list::PanelList;
pub(crate) use pin_strip::{PinStrip, PinStripColors, render_pin_strip};
pub(crate) use question_card::{QuestionAction, QuestionHooks, question_card_key_bindings};
// The panel's own list is built by `PanelList::new`; only the scroll tests'
// fixed-row probe needs the overdraw on its own.
#[cfg(test)]
pub(crate) use render::LIST_OVERDRAW;
pub(crate) use render::render_panel;
pub(crate) use rows::*;
pub(crate) use scroll::scrolled_away_from_tail;
pub(crate) use scroll::sync_follow_mode;
pub(crate) use style::PanelStyle;
pub(crate) use style::RiskLevel;
pub(crate) use style::permission_risk_level;
pub(crate) use style::risk_color;

#[cfg(test)]
mod message_tests;
#[cfg(test)]
mod response_actions_tests;
#[cfg(test)]
mod shimmer_tests;
#[cfg(test)]
mod tests;
