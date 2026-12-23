//! The panel's element tree: the virtualized list, one row of it, and the
//! ended-session banner. The inline permission prompt is `permission_prompt`.

use std::sync::Arc;

use gpui_kit::base::h_flex;
use gpui_kit::component::text::TextViewState;
use gpui_kit::{
    Animation, AnimationExt, App, Entity, IntoElement, ListState, ParentElement, Styled, Window,
    div, rgb,
};
use parking_lot::Mutex;

use super::callbacks::PanelCallbacks;
use super::find::FindHighlight;
use super::message::*;
use super::panel_list::PanelList;
use super::rows::*;
use super::style::ERROR_COLOR;
use super::style::PanelStyle;
use super::summary_row::*;
use crate::consts::{PIN_FLASH_ALPHA, PIN_FLASH_DURATION};
use crate::panel_state::PanelMessage;
use crate::panel_state::PanelState;

/// How much extra space above and below the viewport the list lays out and
/// measures, so scrolling does not pop rows in at the edges.
pub(crate) const LIST_OVERDRAW: f32 = 400.;

/// Renders the full panel as one virtualized list: every message, then a
/// pending permission prompt or an ended-session banner if applicable.
/// Only rows intersecting the viewport (and a modest overdraw) are laid
/// out and measured, so per-frame cost tracks the pane's size rather than
/// the length of the conversation.
///
/// `list` is the caller's `ListState` and must already hold `row_count`
/// items (see `sync_row_count`); the returned element is the `list`
/// scroller itself, which fills the pane. The callbacks in `callbacks` drive
/// the panel's controls: the permission decision, the auto-scroll toggle for
/// the in-flight response, opening or closing a tool-call card by its id, and
/// a manual jump from a message's action bar - the last so the caller can
/// drop auto-scroll without the reconciler pulling the view back to the tail.
pub(crate) fn render_panel(state: Arc<Mutex<PanelState>>, panel: PanelList, style: &PanelStyle,
                           callbacks: PanelCallbacks, cmd_held: bool)
                           -> impl IntoElement {
    panel.markdown.retain(state.lock().messages.len(),
                          panel.list.logical_scroll_top().item_ix);
    let row_state = Arc::clone(&state);
    let row_panel = panel.clone();
    let row_style = style.clone();
    gpui_kit::list(panel.list, move |index, window, cx| {
        let state = row_state.lock();
        let find = row_panel.find.borrow().clone();
        let markdown = row_markdown(index, &state, &row_panel, window, cx);
        if markdown.is_some() {
            row_panel.markdown.highlight(index, find.as_ref(), cx);
        }
        let flash = match row_at(&state, index) {
            Some(PanelRow::Message(message)) => row_panel.pins.flash_for(message),
            _ => None,
        };
        let frame = RowFrame { window,
                               cmd_held,
                               markdown,
                               find,
                               flash };
        render_row(index,
                   &state,
                   &row_style,
                   &row_panel.list,
                   &callbacks,
                   frame)
    }).size_full()
      // `min_w_0` so a wide child (a markdown table, a long command line)
      // clips instead of stretching the pane and pushing the input row's
      // Send button off screen, per `knot-ui-conventions.md`'s "Flex
      // overflow" rule.
      .min_w_0()
      // Only vertical padding survives on the list itself: the virtualizer
      // lays each row out at the full viewport width and paints it at x=0,
      // so `px_*` here would be ignored and the sides would collapse. The
      // side inset and the gap between rows live on each row instead (see
      // `render_row`); top and bottom padding is honoured here.
      .pt_2()
      .pb_2()
      // Set the body size once, here, and let it cascade: a size applied to
      // the `TextView` itself reaches its paint but not the line wrapper's
      // measuring pass, so runs got measured at one size and drawn at
      // another and overlapped each other - worst around inline code, which
      // is measured separately in the mono family.
      .text_size(style.markdown_font_size)
}

/// What one row is drawn with beyond the panel state: the frame's window,
/// the ⌘-hold signal, and a reply's or an open summary's Markdown state.
struct RowFrame<'a> {
    window:   &'a Window,
    cmd_held: bool,
    /// Set only for an assistant reply or an open context summary - see
    /// [`row_markdown`].
    markdown: Option<Entity<TextViewState>>,
    /// The open find (#251), if any.
    find:     Option<FindHighlight>,
    /// The highlight of a message just jumped to from the pin strip, keyed
    /// by the jump (#526).
    flash:    Option<u64>,
}

/// The Markdown state for the row at `index`, when it is an assistant reply
/// or an open context summary: owned by `panel` rather than by the element,
/// so a reply that scrolls out of the laid-out band keeps its parsed height
/// (#246). A summary gets one only while open, so a collapsed one - the
/// usual case, and it can run to pages - is never parsed for display (#663).
fn row_markdown(index: usize, state: &PanelState, panel: &PanelList, window: &Window,
                cx: &mut App)
                -> Option<Entity<TextViewState>> {
    let Some(PanelRow::Message(message_index)) = row_at(state, index)
    else {
        return None;
    };
    let text = match state.messages.get(message_index)? {
        PanelMessage::Assistant(text) => text,
        PanelMessage::ContextSummary(text) if state.is_context_summary_expanded(message_index) => {
            text
        }
        _ => return None,
    };
    Some(panel.markdown
              .state(message_index, text, &panel.list, window, cx))
}

/// Renders a single list row by resolving it against the current panel
/// state. An index past the end draws nothing rather than panicking, so a
/// frame racing a `sync_row_count` splice cannot crash the window.
///
/// Each row carries its own side inset and vertical margin: the virtualizer
/// ignores the list's horizontal padding and has no gap concept, so this is
/// where the content gets its breathing room from the pane edges and from
/// neighbouring rows.
///
/// `frame.window` is the frame's, carried only so the permission row can ask
/// the live keymap what its decision buttons are bound to. `frame.cmd_held` is
/// `WorkspaceWindow::key_hints.shown().is_some()` - the sidebar's own ⌘-hold
/// signal, reused so every message's timestamp shows and hides with it
/// (cmd-hold-timestamps).
fn render_row(index: usize, state: &PanelState, style: &PanelStyle, list: &ListState,
              callbacks: &PanelCallbacks, frame: RowFrame<'_>)
              -> gpui_kit::AnyElement {
    let RowFrame { window,
                   cmd_held,
                   markdown,
                   find,
                   flash, } = frame;
    let row = match row_at(state, index) {
        Some(PanelRow::Message(message_index)) => {
            match compact_row(message_index, state, style.compact_tool_calls) {
                // A tool call the run ahead of it already summarizes: it
                // draws nothing at all, not an empty padded row, so a run
                // reads as the single line it is meant to be.
                CompactRow::Covered => return div().into_any_element(),
                CompactRow::Summary => {
                    let head = state.tool_run_head(message_index)
                                    .unwrap_or_default()
                                    .to_owned();
                    render_tool_run_summary(state.tool_run_summary(message_index),
                                            head,
                                            style,
                                            callbacks.on_toggle_tool_run.clone()).into_any_element()
                }
                CompactRow::Message => {
                    let last_index = state.messages.len().checked_sub(1);
                    let message = &state.messages[message_index];
                    render_message(Message { state,
                                             index: message_index,
                                             is_last: Some(message_index) == last_index,
                                             style,
                                             list,
                                             cmd_held,
                                             markdown,
                                             find: find.as_ref() },
                                   message,
                                   callbacks)
                }
            }
        }
        Some(PanelRow::Input) => match state.pending_input.as_ref() {
            Some(crate::panel_state::PendingInput::Permission(request)) => {
                super::permission_prompt::render_permission_prompt(state,
                                                                   request,
                                                                   style,
                                                                   &callbacks.on_permission_decision,
                                                                   window).into_any_element()
            }
            Some(crate::panel_state::PendingInput::Question(question)) => {
                super::question_card::render_question_card(question, callbacks, window).into_any_element()
            }
            // `row_at` yields `Input` only while something is pending.
            None => div().into_any_element(),
        },
        Some(PanelRow::Ended) => {
            let cause = state.ended
                             .as_ref()
                             .expect("row_at yields Ended only once the session has ended");
            render_ended_banner(cause).into_any_element()
        }
        // How long the turn has run and roughly what it has written, beside
        // the animation (#35). The animation re-arms its own frames, so the
        // clock here advances with it; reading it does no I/O.
        Some(PanelRow::Working) => {
            h_flex().gap_2()
                    .items_center()
                    .child(crate::app_support::working_knot_animation())
                    .children(state.turn_progress(std::time::SystemTime::now())
                                   .map(|progress| {
                                       div().text_xs().opacity(0.7).child(progress.label())
                                   }))
                    .into_any_element()
        }
        None => return div().into_any_element(),
    };
    let row = div().w_full().min_w_0().px_4().py_2().child(row);
    match flash {
        // Fades out on its own; the animation repaints the row until it ends.
        Some(jump) => {
            let color = style.info_color;
            row.with_animation(("panel-pin-flash", jump),
                               Animation::new(PIN_FLASH_DURATION),
                               move |row, delta| {
                                   row.bg(color.opacity(PIN_FLASH_ALPHA * (1. - delta)))
                               })
               .into_any_element()
        }
        None => row.into_any_element(),
    }
}

fn render_ended_banner(cause: &knot_acp::SessionEndCause) -> impl IntoElement {
    div().text_xs()
         .text_color(rgb(ERROR_COLOR))
         .child(format!("Session ended: {cause}"))
}
