//! The toast for a bench entry whose folder no longer exists (#611), and its
//! two ways out: remove the entry, or point it at another folder and deploy
//! it from there.
//!
//! Contract: `openspec/specs/agent-lifecycle/spec.md`, "Bench deployment".
//!
//! The toast stays until it is dismissed or acted on. The sidebar's error
//! line held this message before, where it could be neither dismissed nor
//! acted on.

use std::path::Path;

use gpui_kit::App;
use gpui_kit::Context;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::PathPromptOptions;
use gpui_kit::SharedString;
use gpui_kit::Styled;
use gpui_kit::WeakEntity;
use gpui_kit::Window;
use gpui_kit::base::h_flex;
use gpui_kit::component::Sizable;
use gpui_kit::component::WindowExt;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::notification::Notification;
use knot_core::BenchAgent;
use knot_core::l10n::t;
use knot_core::l10n::t_with;
use uuid::Uuid;

use crate::workspace_window::WorkspaceWindow;
use crate::workspace_window::menus::confirm_then_in_window;

/// The toast's id type. Keyed with the entry's id as well, so a second click
/// on the same stale entry replaces its toast rather than stacking another,
/// and two different stale entries each keep their own.
pub(super) struct BenchFolderMissing;

/// The per-entry key paired with [`BenchFolderMissing`].
pub(super) fn toast_key(id: Uuid) -> SharedString {
    SharedString::from(id.to_string())
}

impl WorkspaceWindow {
    /// Point `entry` at `folder`, close its toast and deploy it from there.
    ///
    /// The new folder is written to the bench first, so the entry keeps it
    /// for later deployments too. If that write fails nothing is deployed and
    /// the toast stays: deploying from a folder the bench does not record
    /// would leave the entry broken for next time. An entry removed elsewhere
    /// while its toast was open is not deployed either; its toast closes, as
    /// there is nothing left for it to fix.
    pub(super) fn relocate_bench_entry(&mut self, mut entry: BenchAgent, folder: &Path,
                                       window: &mut Window, cx: &mut Context<Self>) {
        let folder = folder.to_string_lossy().into_owned();
        let found = match crate::settings_global::write_persisting(cx, |settings| {
                  settings.set_bench_agent_folder(entry.id, folder.clone())
              }) {
            Ok(found) => found,
            Err(error) => {
                report_write_failure(&error, window, cx);
                return;
            }
        };
        window.remove_notification1::<BenchFolderMissing>(toast_key(entry.id), cx);
        if !found {
            return;
        }
        entry.folder = folder;
        self.deploy_bench_entry(&entry, window, cx);
    }
}

/// Tell the user `entry`'s folder is gone, in a toast that stays until it is
/// dismissed and offers Choose Folder… and Remove from Bench.
pub(super) fn report_missing_bench_folder(entry: &BenchAgent, window: &mut Window,
                                          cx: &mut Context<WorkspaceWindow>) {
    let view = cx.weak_entity();
    let entry = entry.clone();
    let message = t_with("sidebar.bench_missing.message",
                         &[("name", &entry.name), ("folder", &entry.folder)]);
    let note = Notification::warning(message).title(t("sidebar.bench_missing.title"))
                                             .id1::<BenchFolderMissing>(toast_key(entry.id))
                                             .autohide(false)
                                             .content(move |_, _, _| {
                                                 h_flex().gap_2()
                                                         .pt_2()
                                                         .child(choose_button(&entry, &view))
                                                         .child(remove_button(&entry))
                                                         .into_any_element()
                                             });
    window.push_notification(note, cx);
}

/// Choose Folder…, the way to keep the entry.
fn choose_button(entry: &BenchAgent, view: &WeakEntity<WorkspaceWindow>) -> Button {
    let entry = entry.clone();
    let view = view.clone();
    Button::new("bench-missing-choose").label(t("sidebar.bench_missing.choose"))
                                       .primary()
                                       .small()
                                       .on_click(move |_, window, app| {
                                           // A closed window has no bench entry
                                           // to fix.
                                           if let Some(view) = view.upgrade() {
                                               view.update(app, |_, cx| {
                                                       choose_bench_folder(&entry, window, cx);
                                                   });
                                           }
                                       })
}

/// Remove from Bench, behind the popover's own confirmation: the same entry
/// leaves the same way wherever it is removed from.
fn remove_button(entry: &BenchAgent) -> Button {
    let id = entry.id;
    let body = t_with("sidebar.bench_popover.confirm_remove_body",
                      &[("name", &entry.name)]);
    Button::new("bench-missing-remove").label(t("sidebar.bench_missing.remove"))
                                       .small()
                                       .on_click(move |_, window, app| {
                                           confirm_then_in_window(window,
                                                                  app,
                                                                  t("sidebar.bench_popover.confirm_remove_title"),
                                                                  body.clone(),
                                                                  move |window, app| {
                                                                      remove_missing_bench_entry(id, window, app);
                                                                  });
                                       })
}

/// Remove from Bench, once confirmed: drop entry `id` and its toast. A failed
/// write keeps the toast, so the user can try again, and says why in a second
/// one.
pub(super) fn remove_missing_bench_entry(id: Uuid, window: &mut Window, cx: &mut App) {
    match crate::settings_global::write_persisting(cx, |settings| settings.remove_bench_agent(id)) {
        Ok(()) => window.remove_notification1::<BenchFolderMissing>(toast_key(id), cx),
        Err(error) => report_write_failure(&error, window, cx),
    }
}

/// Choose Folder…: ask for a folder, then
/// [`WorkspaceWindow::relocate_bench_entry`]. Cancelling the picker changes
/// nothing, and the toast stays up.
fn choose_bench_folder(entry: &BenchAgent, window: &mut Window, cx: &mut Context<WorkspaceWindow>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(t("sidebar.bench_missing.choose_prompt").into()),
    });
    let entry = entry.clone();
    // `spawn_in`: deploying selects the new agent and may push a toast, and
    // both need the window a plain `spawn` closure does not get.
    cx.spawn_in(window, async move |this, cx| {
          let Ok(Ok(Some(paths))) = receiver.await
          else {
              return;
          };
          let Some(folder) = paths.into_iter().next()
          else {
              return;
          };
          // Only fails when the window closed while the picker was up, and
          // then there is no bench toast left to act on.
          this.update_in(cx, |view, window, cx| {
                  view.relocate_bench_entry(entry, &folder, window, cx);
                  cx.notify();
              })
              .ok();
      })
      .detach();
}

/// A bench write that failed, in a toast of its own: the one it came from
/// stays, so the action can be retried.
fn report_write_failure(error: &knot_core::Error, window: &mut Window, cx: &mut App) {
    window.push_notification(Notification::error(t_with("sidebar.bench_missing.write_failed",
                                                        &[("error", &error.to_string())])),
                             cx);
}
