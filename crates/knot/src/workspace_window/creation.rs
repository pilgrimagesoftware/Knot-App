//! Creating an agent from this window, and the header facts a new or
//! selected one contributes.

use std::sync::Arc;

use gpui_kit::App;
use gpui_kit::Context;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::StatefulInteractiveElement;
use gpui_kit::Styled;
use gpui_kit::Window;
use gpui_kit::component::ActiveTheme;
use uuid::Uuid;

use crate::agent_editor::AgentEditorRequest;
use crate::agent_editor::AgentPrefill;
use crate::agent_editor::open_agent_editor;
use crate::app_state;
use crate::workspace_window::WorkspaceWindow;

/// Parameters for [`open_agent_editor`], grouped to keep the function's
/// argument count in check.
pub(crate) struct SelectedAgentHeader {
    pub(crate) avatar:        String,
    pub(crate) name:          String,
    pub(crate) folder:        String,
    pub(crate) header_title:  String,
    /// Snapshotted with the rest of the header but not drawn: the header
    /// shows the agent's identity, and its type is already implied by the
    /// avatar. Kept because the struct is the header's whole snapshot.
    #[allow(dead_code)]
    pub(crate) agent_type:    String,
    /// The agent's state - or that it is not running (#559) - and its diff
    /// stat *lookup*: the outer `Option`
    /// is whether the first refresh has finished, the inner one whether
    /// it found a repository. Only a missing lookup means "still
    /// working" - a folder that is not a git checkout must not sit on
    /// "Getting stats…" for the life of the window.
    pub(crate) state: Option<(crate::app_state::ShownState, Option<Option<knot_git::DiffStats>>)>,
    /// The usage limit that stopped the agent, which the header names in
    /// place of "Error" (#318).
    pub(crate) session_limit: Option<knot_agents::SessionLimit>,
    /// Whether Autopilot is turned off for this agent alone (#323). The
    /// title bar adds the setting it can read there to decide whether to
    /// show the indicator.
    pub(crate) autopilot_off: bool,
}

impl WorkspaceWindow {
    /// Finds the declared config option matching one of `candidates`, for
    /// bucketing the agent's arbitrary option list into the input area's
    /// three fixed selector slots.
    ///
    /// ACP makes `category` optional - "Categories are for UX purposes only
    /// and MUST NOT be required for correctness. Clients MUST handle missing
    /// or unknown categories gracefully"
    /// (<https://agentclientprotocol.com/protocol/v2/session-config-options>).
    /// Requiring it hid every selector, and the prompt's risk colour, from
    /// any compliant agent that left the field off - silently, because each
    /// caller folds the `None` into its own empty state. See issue #194.
    ///
    /// So three passes run in turn: `category`, then `id`, then `name`. A
    /// later pass runs only when the earlier one found nothing anywhere in
    /// the list, so a properly categorized option is never outranked by one
    /// that merely happens to share its id or name.
    ///
    /// Matching is exact and case-insensitive, never a substring: `mode` is
    /// a substring of `model`, so a looser rule would let the permission
    /// slot claim the model option. Ties fall to whichever option the agent
    /// listed first, the priority order ACP asks clients to honour.
    pub(crate) fn find_config_option<'a>(options: &'a [knot_acp::ConfigOption],
                                         candidates: &[&str])
                                         -> Option<&'a knot_acp::ConfigOption> {
        let matches = |field: &str| {
            candidates.iter()
                      .any(|candidate| candidate.eq_ignore_ascii_case(field))
        };
        // A non-select option cannot populate a picker whichever field
        // matched it, so the filter sits outside every pass.
        let selectable = || options.iter().filter(|option| option.kind == "select");

        selectable().find(|option| option.category.as_deref().is_some_and(matches))
                    .or_else(|| selectable().find(|option| matches(&option.id)))
                    .or_else(|| selectable().find(|option| matches(&option.name)))
    }

    pub(super) fn open_new_agent_dialog(&mut self, cx: &mut Context<Self>) {
        open_agent_editor(Arc::clone(&self.store),
                          AgentEditorRequest { workspace_id: self.workspace_id,
                                               prefill:      AgentPrefill::default(),
                                               insert_after: None,
                                               edit_target:  None, },
                          Self::select_and_focus_created_agent(cx),
                          cx);
    }

    /// An `on_created` callback for [`open_agent_editor`] that selects the
    /// new agent (and switches out of the dashboard, if it was open) so it
    /// becomes the visible agent in the sidebar and content pane.
    ///
    /// Through [`Self::show_created_agent`], not the row click's
    /// `reveal_agent`: a `passive` agent is shown but not started (#269).
    pub(super) fn select_and_focus_created_agent(
        cx: &mut Context<Self>)
        -> impl Fn(Uuid, &mut Window, &mut App) + 'static {
        let weak = cx.entity().downgrade();
        move |id, _window, app| {
            if let Some(entity) = weak.upgrade() {
                entity.update(app, |view, cx| view.show_created_agent(id, cx));
            }
        }
    }

    /// The same stat row, made the control that opens the git panel.
    ///
    /// The entry point is here rather than in the agent row's context menu
    /// so `agent-list-ui` needs no change for it, and because burying the
    /// panel behind a right-click hides it from the one place already
    /// pointing at what it shows.
    pub(super) fn render_diff_stats_button(stats: &knot_git::DiffStats, font_family: String,
                                           font_size: gpui_kit::Pixels, cx: &mut Context<Self>)
                                           -> gpui_kit::AnyElement {
        let row = app_state::diff_stats_row(stats,
                                            cx.theme().muted_foreground,
                                            crate::status_palette::status_palette(cx));

        gpui_kit::div()
            .id("agent-git-stats")
            .cursor_pointer()
            .rounded(cx.theme().radius)
            .tooltip({
                let text = knot_core::l10n::t("git_panel.title");
                move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx)
                }
            })
            .on_click(cx.listener(|view, _: &gpui_kit::ClickEvent, _window, cx| {
                          let Some(id) = view.selected_agent
                          else {
                              return;
                          };
                          let Some(folder) = view.agent_folder(id)
                          else {
                              return;
                          };
                          view.toggle_git_panel(id, &folder, cx);
                      }))
            .child(row.font_family(font_family).text_size(font_size))
            .into_any_element()
    }
}
