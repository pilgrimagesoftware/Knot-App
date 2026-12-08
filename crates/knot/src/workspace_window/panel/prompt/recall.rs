//! Recalling the user's most recent prompt (#561): taking it back out of the
//! queue, or stopping the turn it started, and putting what the user wrote
//! back in the composer to fix.
//!
//! Which prompt can be recalled, and the "Recalled" mark, are the panel
//! state's; see `panel_state::recall`.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "Recalling a prompt", and
//! `openspec/specs/queued-message-management/spec.md`, "Recalling a queued
//! prompt".

use gpui_kit::App;
use gpui_kit::AppContext;
use gpui_kit::Context;
use gpui_kit::Window;
use uuid::Uuid;

use crate::composer_style::Palette;
use crate::panel_session::PanelSessionSlot;
use crate::panel_state::PanelState;
use crate::panel_state::PromptDraft;
use crate::workspace_window::WorkspaceWindow;
use crate::workspace_window::prompt_queue;

impl WorkspaceWindow {
    /// Whether `id` has a prompt Recall would take back: one the user wrote
    /// still waiting in the queue, or the one that started the running turn.
    pub(in crate::workspace_window) fn can_recall_prompt(&self, id: Uuid) -> bool {
        let queued = self.panel_prompt_queues.get(&id).is_some_and(|queue| {
                                                          queue.iter().any(|prompt| {
                                                                          prompt.draft.is_some()
                                                                          && !prompt.steering
                                                                      })
                                                      });
        queued
        || self.with_panel_state(id, |state| state.recallable_prompt().is_some())
               .unwrap_or(false)
    }

    /// Recalls `id`'s most recent prompt. Returns whether there was one.
    ///
    /// A prompt still in the queue is the most recent, and has not reached
    /// the agent: it leaves the queue and nothing is cancelled. Otherwise the
    /// prompt that started the running turn is recalled, as
    /// [`Self::recall_panel_prompt_at`] does.
    pub(in crate::workspace_window) fn recall_panel_prompt(&mut self, id: Uuid,
                                                           window: &mut Window,
                                                           cx: &mut Context<Self>)
                                                           -> bool {
        if !self.panel_prompt_inputs.contains_key(&id) {
            return false;
        }
        if let Some(draft) = self.panel_prompt_queues
                                 .get_mut(&id)
                                 .and_then(prompt_queue::take_recallable)
        {
            self.restore_draft(id, &draft, window, cx);
            return true;
        }
        let Some(index) = self.with_panel_state(id, PanelState::recallable_prompt)
                              .flatten()
        else {
            return false;
        };
        self.recall_panel_prompt_at(id, index, window, cx)
    }

    /// Recalls the prompt at `index` in `id`'s conversation, if it is the one
    /// whose turn is running: stops the turn the way Stop does, marks the
    /// prompt recalled and puts its draft in the composer. The prompt and any
    /// partial answer stay in the conversation - the agent has read them.
    pub(in crate::workspace_window) fn recall_panel_prompt_at(&mut self, id: Uuid, index: usize,
                                                              window: &mut Window,
                                                              cx: &mut Context<Self>)
                                                              -> bool {
        // Checked before marking: a recall with nowhere to put the text
        // would lose it.
        if !self.panel_prompt_inputs.contains_key(&id) {
            return false;
        }
        let Some(draft) = self.with_panel_state_mut(id, |state| state.recall(index))
                              .flatten()
        else {
            return false;
        };
        self.stop_panel_prompt(id, cx);
        self.restore_draft(id, &draft, window, cx);
        true
    }

    /// What the recall control on `id`'s running prompt does: recalls the
    /// prompt it was drawn for, through a weak handle so the panel's rows
    /// keep no window alive.
    pub(in crate::workspace_window) fn recall_control(
        id: Uuid, cx: &mut Context<Self>)
        -> impl Fn(usize, &mut Window, &mut App) + 'static {
        let view = cx.entity().downgrade();
        move |index, window, app| {
            if let Some(view) = view.upgrade() {
                view.update(app, |view, cx| {
                        view.recall_panel_prompt_at(id, index, window, cx);
                    });
            }
        }
    }

    /// Puts `draft` in `id`'s composer ahead of whatever the user has typed
    /// since, with the caret at the end, and attaches its files again.
    fn restore_draft(&mut self, id: Uuid, draft: &PromptDraft, window: &mut Window,
                     cx: &mut Context<Self>) {
        let Some(input) = self.panel_prompt_inputs.get(&id).cloned()
        else {
            return;
        };
        // The rows first: the draft's text already holds each file's
        // reference, and the buffer decides which rows survive.
        if !draft.attachments.is_empty() {
            let rows = self.panel_pending_context.entry(id).or_default();
            for path in &draft.attachments {
                if !rows.contains(path) {
                    rows.push(path.clone());
                }
            }
        }
        let text = draft.merged_with(&input.read(cx).value());
        cx.update_entity(&input, |state, cx| {
              state.set_value(text, window, cx);
              let end = state.value().len();
              state.set_selected_range(end..end, cx);
              state.focus(window, cx);
          });
        // `set_value` reports no change, so the chips are restyled here.
        self.restyle_panel_attachments(id, Palette::of(cx), cx);
        cx.notify();
    }

    /// Reads `id`'s panel state, if its session is up.
    fn with_panel_state<T>(&self, id: Uuid, read: impl FnOnce(&PanelState) -> T) -> Option<T> {
        let slot = self.panel_sessions.get(&id)?;
        let guard = slot.lock();
        let PanelSessionSlot::Ready(handle) = &*guard
        else {
            return None;
        };
        let state = handle.state();
        let state = state.lock();
        Some(read(&state))
    }

    /// Changes `id`'s panel state, if its session is up, and marks it for
    /// the next frame.
    fn with_panel_state_mut<T>(&self, id: Uuid, change: impl FnOnce(&mut PanelState) -> T)
                               -> Option<T> {
        let slot = self.panel_sessions.get(&id)?;
        let guard = slot.lock();
        let PanelSessionSlot::Ready(handle) = &*guard
        else {
            return None;
        };
        let state = handle.state();
        let mut state = state.lock();
        Some(change(&mut state))
    }
}
