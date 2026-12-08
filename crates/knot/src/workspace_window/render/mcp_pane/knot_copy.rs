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
use knot_mcp_probe::{ProbeCommand, ServerRow};

use crate::workspace_window::WorkspaceWindow;
use crate::workspace_window::mcp_panel::rows::KnotRow;
use crate::workspace_window::mcp_panel::summary::state_label;

impl WorkspaceWindow {
    /// The line under Knot's row, and the colour it reads in: a copy asking
    /// for attention, in the warning colour, or only that the agent's own
    /// configuration registers the endpoint too.
    pub(super) fn mcp_knot_detail(&self, knot: &KnotRow, cx: &Context<Self>)
                                  -> Option<(String, gpui_kit::Hsla)> {
        if let Some(copy) = knot.copies_needing_attention().next() {
            let text = knot_core::l10n::t_with("mcp.cli_copy_needs_attention",
                                               &[("agent", &self.mcp_agent_label()),
                                                 ("name", &copy.name),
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
                                              &[("name", &copy.name), ("agent", &agent)]);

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
fn confirm_removal(agent_id: uuid::Uuid, copy: &ServerRow, removal: &[ProbeCommand],
                   agent: &str, window: &mut gpui_kit::Window, cx: &mut Context<WorkspaceWindow>) {
    let view = cx.entity();
    let copy = copy.clone();
    // Shown through `visible`, like the MCP confirmation dialog: the name
    // comes from another program's output, and the person confirming must
    // see every character of what will run.
    let command = knot_git::visible(&removal.iter()
                                            .map(ProbeCommand::label)
                                            .collect::<Vec<_>>()
                                            .join(" && "));
    let scopes = copy.scopes
                     .iter()
                     .map(|scope| scope.as_str())
                     .collect::<Vec<_>>()
                     .join(", ");
    let title = knot_core::l10n::t_with("mcp.remove_cli_copy_title", &[("agent", agent)]);
    let body =
        knot_core::l10n::t_with("mcp.remove_cli_copy_body",
                                &[("command", &command), ("agent", agent), ("scopes", &scopes)]);
    window.open_alert_dialog(cx, move |alert, _, _| {
              let view = view.clone();
              let copy = copy.clone();
              alert.title(title.clone())
                   .description(body.clone())
                   .confirm()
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
