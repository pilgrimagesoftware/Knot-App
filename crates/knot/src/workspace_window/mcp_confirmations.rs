//! The dialog an MCP call waits on before it runs a command the user did not
//! write, or puts a worktree outside its repository's parent
//! (`openspec/changes/mcp-auth/design.md` D9).
//!
//! The tool layer queues the request from the MCP server's thread; the
//! window that owns the requesting agent claims it on its repaint poll and
//! shows one dialog at a time, the next once the last is gone. Allow answers
//! yes; Deny, Escape, or the dialog going away unanswered answers no, and the
//! call fails with nothing created. The call's own timeout answers no if nobody
//! does; a request the call has stopped waiting for is never opened, and a
//! dialog already open for one says it expired and stops offering Allow.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::Weak;
use std::time::Instant;

use gpui_kit::Context;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::{Disableable as _, WindowExt};
use gpui_kit::{InteractiveElement as _, ParentElement as _, Styled as _, div};
use knot_git::visible;
use knot_mcp_tools::{ConfirmationRequest, PendingConfirmation};
use parking_lot::Mutex;
use uuid::Uuid;

use crate::consts::MCP_CONFIRM_ALLOW_DELAY;
use crate::workspace_window::WorkspaceWindow;

/// The request a dialog shows, until the first answer empties it.
type Slot = Arc<Mutex<Option<PendingConfirmation>>>;

/// A window's hold on the confirmation it is showing.
pub(in crate::workspace_window) type ShownConfirmation = Weak<Mutex<Option<PendingConfirmation>>>;

/// When a dialog's Allow can be clicked: once the dialog has been drawn in
/// front of every other, in the active window, for
/// [`MCP_CONFIRM_ALLOW_DELAY`].
#[derive(Default)]
struct AllowDelay {
    dialog:      Cell<Option<DialogId>>,
    /// The first frame drawn since the dialog last came to the front.
    front_since: Cell<Option<Instant>>,
}

impl AllowDelay {
    /// Notes that the dialog is being drawn, and whether Allow is ready. The
    /// window is redrawn once it is.
    fn draw(&self, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) -> bool {
        if !self.in_front(window, cx) {
            self.front_since.set(None);
            return false;
        }
        if self.front_since.get().is_none() {
            self.front_since.set(Some(cx.background_executor().now()));
            window.spawn(cx, async move |cx| {
                      cx.background_executor()
                        .timer(MCP_CONFIRM_ALLOW_DELAY)
                        .await;
                      let _ = cx.update(|window, _| window.refresh());
                  })
                  .detach();
        }
        self.ready(window, cx)
    }

    fn ready(&self, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) -> bool {
        let now = cx.background_executor().now();
        self.in_front(window, cx)
        && self.front_since
               .get()
               .is_some_and(|since| now.duration_since(since) >= MCP_CONFIRM_ALLOW_DELAY)
    }

    /// Whether the dialog is the top one of the active window. gpui redraws a
    /// window when it is activated or deactivated, so `draw` sees each change.
    fn in_front(&self, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) -> bool {
        let dialog = self.dialog.get();
        window.is_window_active() && dialog.is_some() && window.active_dialog(cx) == dialog
    }
}

impl WorkspaceWindow {
    /// Opens a dialog for the first queued request from an agent in this
    /// workspace, unless this window is still showing one. Requests from
    /// another workspace's agents are left for that window; one from an agent
    /// no window knows is claimed by the first window to look, so it is never
    /// left to time out unseen.
    ///
    /// The rest stay on the queue in order, where they can still expire and
    /// where closing this window doesn't take them along.
    pub(in crate::workspace_window) fn show_mcp_confirmations(&mut self, cx: &mut Context<Self>) {
        let Some(queue) = cx.try_global::<crate::app_support::Confirmations>()
                            .map(|global| Arc::clone(&global.0))
        else {
            return;
        };
        // A request whose call stopped waiting is dropped here rather than
        // shown: Allow could not reach it.
        let requesters: Vec<Uuid> = {
            let mut queue = queue.lock();
            queue.retain(|pending| !pending.is_abandoned());
            queue.iter()
                 .map(|pending| pending.request.requester)
                 .collect()
        };
        if requesters.is_empty() || self.mcp_confirmation.strong_count() > 0 {
            return;
        }
        // Read apart, so the queue's lock and the store's are never held
        // together.
        let mine = self.workspace_agent_ids();
        let next = {
            let store = self.store.lock();
            requesters.into_iter().find(|requester| {
                                      mine.contains(requester) || store.agent(*requester).is_none()
                                  })
        };
        let Some(pending) =
            next.and_then(|requester| {
                    let mut queue = queue.lock();
                    let index = queue.iter()
                                     .position(|pending| pending.request.requester == requester)?;
                    Some(queue.remove(index))
                })
        else {
            return;
        };
        let slot: Slot = Arc::new(Mutex::new(Some(pending)));
        self.mcp_confirmation = Arc::downgrade(&slot);
        let window = self.window_handle;
        // Deferred: this runs inside the view's update, and opening a dialog
        // updates the window.
        cx.defer(move |app| {
              let opened = window.update(app, |_, window, cx| open(Arc::clone(&slot), window, cx));
              // The window is closing: back to the head of the queue.
              if opened.is_err()
                 && let Some(pending) = slot.lock().take()
              {
                  queue.lock().insert(0, pending);
              }
          });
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

/// Shows the dialog for the request in `slot` in `window`. The answer is taken
/// once: the dialog's builder runs on every frame, so the request sits behind a
/// shared slot that the first answer empties. Only the dialog keeps the slot,
/// which is how the window knows it is gone.
///
/// Only a click on **Allow** allows, once [`AllowDelay`] has passed. Deny has
/// the focus and is the only button that can take it, so Enter and Space deny,
/// and so do Escape and closing the dialog any other way: an agent can raise
/// this dialog while the user is typing, and a keystroke meant for something
/// else must not approve a command (review of #522).
///
/// If the call stops waiting while the dialog is open, the dialog says so
/// and Allow is disabled: [`watch_for_expiry`] redraws it once that happens.
fn open(slot: Slot, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    let Some(text) = slot.lock().as_ref().map(|pending| body(&pending.request))
    else {
        return;
    };
    watch_for_expiry(Arc::downgrade(&slot), window, cx);
    let delay = Rc::new(AllowDelay::default());
    let drawn = Rc::clone(&delay);
    let dialog =
        window.open_alert_dialog(cx, move |alert, window, cx| {
                  let ready = drawn.draw(window, cx);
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
                       .footer(footer(Arc::clone(&slot), Rc::clone(&drawn), ready && !expired))
                       .on_ok(move |_, _, _| {
                           answer(&on_enter, false);
                           true
                       })
                       .on_cancel(move |_, _, _| {
                           answer(&on_escape, false);
                           true
                       })
              });
    delay.dialog.set(Some(dialog));
}

/// Redraws the window once the request in `slot` is abandoned, so its open
/// dialog shows that it expired without waiting for unrelated input. Holds
/// the slot weakly: the dialog owns it, and closing the dialog ends the
/// watch.
fn watch_for_expiry(slot: ShownConfirmation, window: &mut gpui_kit::Window,
                    cx: &mut gpui_kit::App) {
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
/// and only while `enabled`: it is not a tab stop, since the focused button
/// takes Enter and Space.
fn footer(slot: Slot, delay: Rc<AllowDelay>, enabled: bool) -> impl gpui_kit::IntoElement {
    let deny = Arc::clone(&slot);
    gpui_kit::base::h_flex().w_full()
                            .justify_end()
                            .gap_2()
                            .child(div().debug_selector(|| "mcp-confirm-deny".into())
                                        .child(Button::new("mcp-confirm-deny")
                                                   .label(knot_core::l10n::t("mcp_confirm.deny"))
                                                   .with_variant(ButtonVariant::Primary)
                                                   .on_click(move |_, window, cx| {
                                                       if answer(&deny, false) {
                                                           window.close_dialog(cx);
                                                       }
                                                   })))
                            .child(div().debug_selector(|| "mcp-confirm-allow".into())
                                        .child(Button::new("mcp-confirm-allow")
                                                   .label(knot_core::l10n::t("mcp_confirm.allow"))
                                                   .with_variant(ButtonVariant::Danger)
                                                   .disabled(!enabled)
                                                   .tab_stop(false)
                                                   .on_click(move |_, window, cx| {
                                                       if delay.ready(window, cx)
                                                          && answer(&slot, true)
                                                       {
                                                           window.close_dialog(cx);
                                                       }
                                                   })))
}

/// Answers the request in `slot`, unless it already has an answer. Returns
/// whether this was the answer, and so whether the dialog has yet to close.
fn answer(slot: &Mutex<Option<PendingConfirmation>>, confirmed: bool) -> bool {
    let Some(pending) = slot.lock().take()
    else {
        return false;
    };
    pending.answer(confirmed);
    true
}

#[cfg(test)]
mod tests;
