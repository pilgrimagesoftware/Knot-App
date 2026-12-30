//! Holding an agent while the user reads its conversation (#589): setting
//! and ending the hold, and what the pane draws for it - the control on each
//! response and the strip above the composer.
//!
//! The agent's menus hold and release it too (`menus::agent_row_actions`),
//! for when no response shows its control (#708).
//!
//! The flag itself is the store's (`knot_agents::Agent::held`), since
//! `check-messages` and `list-agents` answer from it on the MCP server's
//! thread. The paths a hold stops - the inbox nudge, the fresh-context
//! restart, a scheduled start, idling and Autopilot's reply - each read it
//! where they decide.
//!
//! Contract: `openspec/specs/agent-hold/spec.md`.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::h_flex;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::{AnyElement, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement};
use gpui_kit::{Styled, Window, div};
use knot_core::l10n::{t, t_count};
use uuid::Uuid;

use super::WorkspaceWindow;
use super::prompt_queue::{self, PromptOrigin};
use crate::panel_view::HoldControl;

impl WorkspaceWindow {
    /// Whether the user is holding `id`.
    pub(super) fn is_held(&self, id: Uuid) -> bool {
        self.store.lock().agent(id).is_some_and(|agent| agent.held)
    }

    /// Holds `id`: its messages wait, and the conversation stops following
    /// new output so what the user is reading stays put. A turn under way
    /// goes on.
    pub(super) fn hold_agent(&mut self, id: Uuid) {
        self.store.lock().set_held(id, true);
        // What Knot queued by itself would go ahead of the user's answer.
        if let Some(queue) = self.panel_prompt_queues.get_mut(&id) {
            prompt_queue::drop_nudges(queue);
        }
        self.withdraw_autopilot_replies(id);
        // Forgotten even when the agent received its nudge: the hold may
        // have kept the message from the turn that nudge started, so it is
        // owed another. One it did read is no longer unread, and gets none.
        self.nudged_messages.remove(&id);
        self.stop_following(id);
    }

    /// Takes any reply Autopilot has waiting for `id` out of its queue, and
    /// says so in the conversation.
    pub(super) fn withdraw_autopilot_replies(&mut self, id: Uuid) {
        if self.panel_prompt_queues
               .get_mut(&id)
               .is_some_and(prompt_queue::drop_autopilot_replies)
        {
            self.autopilot_notice(id, "autopilot.notice.held");
        }
    }

    /// Ends the user's hold on `id`, if there is one. The next poll nudges
    /// it about what it has not read.
    pub(super) fn release_agent(&mut self, id: Uuid) {
        self.store.lock().set_held(id, false);
    }

    /// Ends a hold on `id` now that a prompt of `origin` has been handed to
    /// it: the user's answer does, a prompt Knot sent by itself does not.
    ///
    /// Called on the hand-over, not when the user presses Return: a prompt
    /// still queued behind a turn leaves the agent held, or that turn could
    /// read its inbox before the answer reached it.
    pub(super) fn release_for_prompt(&mut self, id: Uuid, origin: PromptOrigin) {
        match origin {
            PromptOrigin::User => self.release_agent(id),
            PromptOrigin::InboxNudge | PromptOrigin::Startup | PromptOrigin::Autopilot => {}
        }
    }

    /// How many messages wait on the user's holds in this workspace, noting
    /// it: whether that has changed since the last poll. They arrive on the
    /// MCP server's thread, and nothing else repaints the strip counting
    /// them.
    pub(super) fn held_messages_changed(&mut self) -> bool {
        let waiting =
            {
                let (store, messages) = (self.store.lock(), self.messages.lock());
                super::workspace_agent_ids(&store, self.workspace_id)
                .into_iter()
                .filter(|id| store.agent(*id).is_some_and(|agent| agent.held))
                .map(|id| messages.unread_count(id))
                .sum()
            };
        std::mem::replace(&mut self.drawn_held_messages, waiting) != waiting
    }

    /// What each of `id`'s responses draws its hold control from.
    pub(super) fn hold_control(&self, id: Uuid, cx: &Context<Self>) -> HoldControl {
        let held = self.is_held(id);
        let view = cx.entity().downgrade();
        HoldControl { held,
                      on_toggle: Rc::new(move |cx| {
                          let Some(view) = view.upgrade()
                          else {
                              return;
                          };
                          view.update(cx, |view, cx| {
                                  if held {
                                      view.release_agent(id);
                                  }
                                  else {
                                      view.hold_agent(id);
                                  }
                                  cx.notify();
                              });
                      }) }
    }

    /// The strip above `id`'s composer while it is held: that it is, what
    /// waits, and Release. The response's own control scrolls away with it,
    /// so this is the one always in view.
    pub(super) fn render_hold_strip(&self, id: Uuid, cx: &Context<Self>) -> Option<AnyElement> {
        // One lock at a time, and both gone before anything is drawn.
        let restart_due = {
            let store = self.store.lock();
            store.agent(id)
                 .filter(|agent| agent.held)?
                 .awaits_fresh_context()
        };
        let waiting = self.messages.lock().unread_count(id);
        let details =
            (waiting > 0).then(|| t_count("panel.hold_waiting", waiting as u64, &[]))
                         .into_iter()
                         .chain(restart_due.then(|| t("panel.hold_restart_due")))
                         .map(|text| div().text_color(cx.theme().muted_foreground).child(text));
        Some(h_flex().debug_selector(|| "panel-hold-strip".into())
                     .w_full()
                     .min_w_0()
                     .gap_2()
                     .items_center()
                     .text_sm()
                     .child(Icon::new(IconName::Hand).small().flex_shrink_0())
                     .child(h_flex().flex_1()
                                    .min_w_0()
                                    .flex_wrap()
                                    .gap_x_2()
                                    .child(t("panel.hold_strip"))
                                    .children(details))
                     .child(Button::new(("panel-hold-release", super::chrome::element_key(id)))
                         .label(t("panel.release_agent"))
                         .outline()
                         .xsmall()
                         .debug_selector(|| "panel-hold-release".into())
                         .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                                       view.release_from_strip(id, window, cx);
                                   })))
                     .into_any_element())
    }

    /// Releases `id` from the strip, which goes with the hold and takes the
    /// focused button along: focus moves to the composer, since with none
    /// the window's shortcuts stop working.
    fn release_from_strip(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        self.release_agent(id);
        let input = self.panel_prompt_input(id, window, cx);
        input.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
