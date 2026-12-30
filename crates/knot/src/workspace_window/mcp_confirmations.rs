//! The dialog an MCP call waits on before it runs a command the user did not
//! write, or puts a worktree outside its repository's parent
//! (`openspec/changes/mcp-auth/design.md` D9).
//!
//! The tool layer queues the request from the MCP server's thread; the
//! window that owns the requesting agent claims it on its repaint poll and
//! shows one dialog per request. Allow answers yes; Deny, Escape, or the
//! dialog going away unanswered answers no, and the call fails with nothing
//! created. The call's own timeout answers no if nobody does; a request the
//! call has stopped waiting for is never opened, and a dialog already open
//! for one says it expired and stops offering Allow.

use std::sync::Arc;

use gpui_kit::Context;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{Disableable as _, WindowExt};
use gpui_kit::{InteractiveElement as _, ParentElement as _, Styled as _, div};
use knot_git::visible;
use knot_mcp_tools::{ConfirmationRequest, PendingConfirmation};
use parking_lot::Mutex;

use crate::workspace_window::WorkspaceWindow;

impl WorkspaceWindow {
    /// Opens a dialog for each queued request from an agent in this
    /// workspace. Requests from another workspace's agents stay queued for
    /// that window; one from an agent no window knows is claimed by the
    /// first window to look, so it is never left to time out unseen.
    pub(in crate::workspace_window) fn show_mcp_confirmations(&mut self, cx: &mut Context<Self>) {
        let Some(queue) = cx.try_global::<crate::app_support::Confirmations>()
                            .map(|global| Arc::clone(&global.0))
        else {
            return;
        };
        let mine = self.workspace_agent_ids();
        // Taken out and the rest put back, so the queue's lock and the
        // store's are never held together. A request whose call stopped
        // waiting is dropped here rather than shown: Allow could not reach it.
        let waiting: Vec<PendingConfirmation> =
            std::mem::take(&mut *queue.lock()).into_iter()
                                              .filter(|pending| !pending.is_abandoned())
                                              .collect();
        if waiting.is_empty() {
            return;
        }
        let (claimed, kept): (Vec<PendingConfirmation>, Vec<PendingConfirmation>) = {
            let store = self.store.lock();
            waiting.into_iter().partition(|pending| {
                                   let requester = pending.request.requester;
                                   mine.contains(&requester) || store.agent(requester).is_none()
                               })
        };
        queue.lock().extend(kept);
        let window = self.window_handle;
        for pending in claimed {
            // Deferred: this runs inside the view's update, and opening a
            // dialog updates the window.
            cx.defer(move |app| {
                  let _ = window.update(app, |_, window, cx| open(pending, window, cx));
              });
        }
    }
}

/// The dialog's text for `request`.
///
/// Every value from the call is shown through [`knot_git::visible`], so a
/// command or path cannot hide part of itself from the person approving it.
pub(in crate::workspace_window) fn body(request: &ConfirmationRequest) -> String {
    let folder = visible(&request.folder.display().to_string());
    let agent = visible(&request.requester_name);
    match &request.command {
        Some(command) => {
            let command = visible(command);
            let mut body = knot_core::l10n::t_with("mcp_confirm.command_body",
                                                   &[("agent", &agent),
                                                     ("command", &command),
                                                     ("folder", &folder)]).to_string();
            if request.distant_worktree {
                body.push_str("\n\n");
                body.push_str(&knot_core::l10n::t("mcp_confirm.distant_note"));
            }
            body
        }
        None => knot_core::l10n::t_with("mcp_confirm.worktree_body",
                                        &[("agent", &agent), ("folder", &folder)]).to_string(),
    }
}

/// Shows `pending`'s dialog in `window`. The answer is taken once: the
/// dialog's builder runs on every frame, so the request sits behind a shared
/// slot that the first answer empties.
///
/// Only a click on **Allow** allows. Deny has the focus and is the only button
/// that can take it, so Enter and Space deny, and so do Escape and closing the
/// dialog any other way: an agent can raise this dialog while the user is
/// typing, and a keystroke meant for something else must not approve a command
/// (review of #522).
///
/// If the call stops waiting while the dialog is open, the dialog says so
/// and Allow is disabled: [`watch_for_expiry`] redraws it once that happens.
fn open(pending: PendingConfirmation, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    let text = body(&pending.request);
    let slot = Arc::new(Mutex::new(Some(pending)));
    watch_for_expiry(Arc::downgrade(&slot), window, cx);
    window.open_alert_dialog(cx, move |alert, _, _| {
              let (on_enter, on_escape) = (Arc::clone(&slot), Arc::clone(&slot));
              let expired = slot.lock()
                                .as_ref()
                                .is_some_and(PendingConfirmation::is_abandoned);
              let description = if expired {
                  knot_core::l10n::t("mcp_confirm.expired").to_string()
              }
              else {
                  text.clone()
              };
              alert.title(knot_core::l10n::t("mcp_confirm.title"))
                   .description(description)
                   .footer(footer(Arc::clone(&slot), expired))
                   .on_ok(move |_, _, _| {
                       answer(&on_enter, false);
                       true
                   })
                   .on_cancel(move |_, _, _| {
                       answer(&on_escape, false);
                       true
                   })
          });
}

/// Redraws the window once the request in `slot` is abandoned, so its open
/// dialog shows that it expired without waiting for unrelated input. Holds
/// the slot weakly: the dialog owns it, and closing the dialog ends the
/// watch.
fn watch_for_expiry(slot: std::sync::Weak<Mutex<Option<PendingConfirmation>>>,
                    window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    window.spawn(cx, async move |cx| {
              loop {
                  cx.background_executor()
                    .timer(crate::consts::MCP_CONFIRM_EXPIRY_POLL_INTERVAL)
                    .await;
                  let Some(slot) = slot.upgrade()
                  else {
                      break;
                  };
                  let abandoned = slot.lock().as_ref().map(PendingConfirmation::is_abandoned);
                  match abandoned {
                      // Answered: the dialog is closing.
                      None => break,
                      Some(true) => {
                          let _ = cx.update(|window, _| window.refresh());
                          break;
                      }
                      Some(false) => {}
                  }
              }
          })
          .detach();
}

/// Deny and Allow, Deny first and the default. Allow answers only to a click,
/// and not at all once the request has `expired`: it is not a tab stop, since
/// the focused button takes Enter and Space.
fn footer(slot: Arc<Mutex<Option<PendingConfirmation>>>, expired: bool)
          -> impl gpui_kit::IntoElement {
    let deny = Arc::clone(&slot);
    gpui_kit::base::h_flex().w_full()
                            .justify_end()
                            .gap_2()
                            .child(Button::new("mcp-confirm-deny")
                                       .label(knot_core::l10n::t("mcp_confirm.deny"))
                                       .with_variant(ButtonVariant::Primary)
                                       .on_click(move |_, window, cx| {
                                           answer(&deny, false);
                                           window.close_dialog(cx);
                                       }))
                            .child(div().debug_selector(|| "mcp-confirm-allow".into())
                                        .child(Button::new("mcp-confirm-allow")
                                                   .label(knot_core::l10n::t("mcp_confirm.allow"))
                                                   .with_variant(ButtonVariant::Danger)
                                                   .disabled(expired)
                                                   .tab_stop(false)
                                                   .on_click(move |_, window, cx| {
                                                       answer(&slot, true);
                                                       window.close_dialog(cx);
                                                   })))
}

/// Answers the request in `slot`, if it is still unanswered.
fn answer(slot: &Mutex<Option<PendingConfirmation>>, confirmed: bool) {
    if let Some(pending) = slot.lock().take() {
        pending.answer(confirmed);
    }
}

#[cfg(test)]
mod tests;
