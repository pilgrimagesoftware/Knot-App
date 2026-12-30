//! What Knot's own row says about a copy of its server in the agent's own
//! configuration, and the control that removes one (#549).
//!
//! Such a copy was added to the CLI by hand. It has no credential for Knot's
//! local endpoint, so it cannot sign in, and every other process running the
//! same CLI - the user's own terminal sessions, tools that run it in the
//! background - keeps retrying it. The collapsed header names it as needing
//! attention, so the row it is folded into has to say why, and offer the fix:
//! the CLI's own remove command, run after a confirmation, for exactly the
//! scopes the probe found it in.

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, WindowExt};
use gpui_kit::{
    ClickEvent, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div,
};
use knot_git::visible;
use knot_mcp_probe::{ConfigScope, ScopedRemoval, ServerRow};

use crate::controls::ConfirmDestructive;
use crate::workspace_window::WorkspaceWindow;
use crate::workspace_window::mcp_panel::rows::KnotRow;
use crate::workspace_window::mcp_panel::summary::state_label;

impl WorkspaceWindow {
    /// The line under Knot's row, and the colour it reads in: a copy asking
    /// for attention, in the warning colour, or only that the agent's own
    /// configuration registers the endpoint too.
    pub(super) fn mcp_knot_detail(&self, knot: &KnotRow, cx: &Context<Self>)
                                  -> Option<(String, gpui_kit::Hsla)> {
        // A removal that failed in some scope says so first, in the danger
        // colour: the copy may still be there, and the user asked for it gone.
        let failed = self.selected_agent
                         .and_then(|id| self.mcp_section(id))
                         .map_or_else(Vec::new, |section| section.removals_failed().to_vec());
        if !failed.is_empty() {
            let detail = failed.iter()
                               .map(|(scope, error)| format!("{scope}: {}", visible(error)))
                               .collect::<Vec<_>>()
                               .join("; ");
            let text = knot_core::l10n::t_with("mcp.remove_cli_copy_failed",
                                               &[("agent", &self.mcp_agent_label()),
                                                 ("failures", &detail)]);
            return Some((text, cx.theme().danger));
        }
        if let Some(copy) = knot.copies_needing_attention().next() {
            let text = knot_core::l10n::t_with("mcp.cli_copy_needs_attention",
                                               &[("agent", &self.mcp_agent_label()),
                                                 ("name", &visible(&copy.name)),
                                                 ("state", &state_label(copy.state))]);
            return Some((text, cx.theme().warning));
        }

        knot.also_configured()
            .then(|| (knot_core::l10n::t("mcp.also_configured"), cx.theme().muted_foreground))
    }

    /// The control that removes a copy asking for attention from the agent's
    /// configuration, or `None` when there is none, or this agent's CLI
    /// offers no scoped removal for it.
    pub(super) fn mcp_remove_copy_control(&self, index: usize, knot: &KnotRow,
                                          cx: &mut Context<Self>)
                                          -> Option<gpui_kit::AnyElement> {
        let agent_id = self.selected_agent?;
        let (copy, removal) =
            knot.copies_needing_attention().find_map(|copy| {
                                                let removal = self.mcp_removal(agent_id, copy, cx);
                                                (!removal.is_empty()).then(|| {
                                                                         (copy.clone(), removal)
                                                                     })
                                            })?;
        let agent = self.mcp_agent_label();
        let tooltip = knot_core::l10n::t_with("mcp.action_remove_cli_copy",
                                              &[("name", &visible(&copy.name)), ("agent", &agent)]);

        Some(div().id(("mcp-remove-copy", index as u64))
                  .p_1()
                  .rounded_sm()
                  .cursor_pointer()
                  .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                  .on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
                                  confirm_removal(agent_id, &copy, &removal, &agent, window, cx);
                              }))
                  .child(Icon::new(IconName::Trash).size_3()
                                                   .text_color(cx.theme().danger))
                  .into_any_element())
    }

    /// The selected agent's product name, for the sentences that name its CLI.
    fn mcp_agent_label(&self) -> String {
        let agent_type = self.selected_agent.and_then(|id| {
                                                self.store
                                                    .lock()
                                                    .agent(id)
                                                    .map(|agent| agent.agent_type.clone())
                                            });
        agent_type.map_or_else(String::new, |id| {
                      knot_core::agent_type::label(&id).to_owned()
                  })
    }
}

/// Asks before removing: the command edits the user's own CLI configuration,
/// outside anything Knot manages. Confirmed, it runs ahead of the next probe,
/// which shows the result.
fn confirm_removal(agent_id: uuid::Uuid, copy: &ServerRow, removal: &[ScopedRemoval],
                   agent: &str, window: &mut gpui_kit::Window, cx: &mut Context<WorkspaceWindow>) {
    let view = cx.entity();
    let copy = copy.clone();
    let title = knot_core::l10n::t_with("mcp.remove_cli_copy_title", &[("agent", agent)]);
    let body = removal_body(removal, agent);
    window.open_alert_dialog(cx, move |alert, _, _| {
              let view = view.clone();
              let copy = copy.clone();
              alert.title(title.clone())
                   .description(body.clone())
                   .confirm_destructive()
                   .on_ok(move |_, _, app| {
                       view.update(app, |view, cx| {
                               if view.request_mcp_removal(agent_id, &copy, cx) {
                                   cx.notify();
                               }
                           });
                       true
                   })
          });
}

/// The confirmation's text: every command that will run, one per line, each
/// quoted the way a shell would read it back to the same arguments, and a
/// warning when one edits the project's shared `.mcp.json`.
pub(super) fn removal_body(removal: &[ScopedRemoval], agent: &str) -> String {
    let scopes = removal.iter()
                        .map(|removal| removal.scope.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
    let mut body = knot_core::l10n::t_with("mcp.remove_cli_copy_body",
                                           &[("commands", &removal_commands_text(removal)),
                                             ("agent", agent),
                                             ("scopes", &scopes)]);
    if removal.iter()
              .any(|removal| removal.scope == ConfigScope::Project)
    {
        body.push_str("\n\n");
        body.push_str(&knot_core::l10n::t("mcp.remove_cli_copy_project_note"));
    }
    body
}

/// The commands, one per line. Each is quoted with `shell_words::join` so the
/// word boundaries shown are the arguments that run - a name holding spaces
/// or `&&` reads as one argument - and then shown through `visible`, like the
/// MCP confirmation dialog, so no character of it can hide. Nothing is run
/// through a shell; this is only what the user reads before confirming.
pub(super) fn removal_commands_text(removal: &[ScopedRemoval]) -> String {
    removal.iter()
           .map(|removal| {
               let words = std::iter::once(removal.command.program.as_str())
                   .chain(removal.command.args.iter().map(String::as_str));
               visible(&shell_words::join(words))
           })
           .collect::<Vec<_>>()
           .join("\n")
}
