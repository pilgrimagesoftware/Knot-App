//! Shared agent-card grid used by both the workspace-scoped in-place
//! dashboard (`WorkspaceWindow`) and the global `CommandCenterWindow`.
//! See `openspec/changes/dashboard-view/design.md`.

use gpui_kit::base::{StyledExt, h_flex, v_flex};
use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::{
    ClickEvent, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, hsla, px, rgb,
};
use uuid::Uuid;

use crate::app_support::single_line;
use crate::consts;
use crate::status_palette::StatusPalette;

pub(crate) const CARD_WIDTH: f32 = 280.;
/// Every agent card is this tall, whatever it has to show. Two of a card's
/// four rows are conditional (the status line, the diff stat), so sizing to
/// content left neighbouring cards visibly uneven; a fixed height keeps the
/// grid uniform and the rows top-aligned within it.
///
/// It includes the quick-prompt field's row (#10) for every card, a shell
/// agent's included, which leaves that row empty so the rows stay level.
pub(crate) const CARD_HEIGHT: f32 = 160.;
pub(crate) const GRID_SPACING: f32 = 16.;

/// One agent's data as needed by a dashboard card - a plain snapshot, not a
/// reference into the live `AgentStore`, so the render function has no
/// borrow-lifetime tie to the caller's lock.
#[derive(Debug, Clone)]
pub(crate) struct DashboardAgent {
    pub id:            Uuid,
    pub avatar:        String,
    pub name:          String,
    pub folder_name:   String,
    pub state:         knot_agents::AgentState,
    pub is_shell:      bool,
    pub header_title:  String,
    /// Why the agent is waiting on the user, shown under its status while
    /// it is (#344); see `knot_agents::Agent::input_reason`.
    pub input_reason:  Option<String>,
    /// The usage limit that stopped it, named in place of "Error" (#318);
    /// see `knot_agents::Agent::active_session_limit`.
    pub session_limit: Option<knot_agents::SessionLimit>,
    pub git_stats:     Option<knot_git::DiffStats>,
    /// Whether the agent has a session a prompt can reach - a terminal
    /// session, or a panel session connecting or ready - in a workspace
    /// window that is open (#10). Not `activated`: closing a window drops its
    /// sessions without clearing that, so an agent in a closed window read
    /// as running with nothing to send to.
    pub has_session:   bool,
    /// The card's quick-prompt field (#10), owned by the view drawing the
    /// grid. `None` for a shell agent, which has none.
    pub quick_prompt:  Option<gpui_kit::Entity<gpui_kit::component::input::InputState>>,
}

impl DashboardAgent {
    /// What the card shows for the agent, by the card's own measure of
    /// running: the session its working indicator and the summary row read,
    /// so the label cannot call an agent the indicator shows as stopped
    /// "Idle" (#559).
    pub(crate) fn shown(&self) -> crate::app_state::ShownState {
        crate::app_state::ShownState::of(self.state, self.has_session)
    }

    /// The line under the card's title: why the agent waits (#344), or when
    /// its usage limit lifts (#318). A stopped agent keeps the reason it was
    /// waiting for, which "Not running" above it would contradict, so the
    /// reason shows only while the agent runs. The limit stays, since a
    /// stopped agent in `Error` still shows its live state.
    pub(crate) fn reason_line(&self) -> Option<String> {
        let live = matches!(self.shown(), crate::app_state::ShownState::Live(_));
        live.then(|| self.input_reason.clone())
            .flatten()
            .or_else(|| {
                self.session_limit
                    .as_ref()
                    .and_then(crate::app_state::session_limit_resets)
            })
    }
}

/// One workspace's section as needed by a dashboard grid.
#[derive(Debug, Clone)]
pub(crate) struct DashboardWorkspace {
    pub id:        Uuid,
    pub name:      String,
    pub color_hex: String,
    pub agents:    Vec<DashboardAgent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum DashboardSort {
    #[default]
    Manual,
    Name,
    Status,
}

impl DashboardSort {
    pub fn label(self) -> String {
        let key = match self {
            DashboardSort::Manual => "dashboard.sort.manual",
            DashboardSort::Name => "dashboard.sort.name",
            DashboardSort::Status => "dashboard.sort.status",
        };
        knot_core::l10n::t(key)
    }

    /// Rank used for `Status` sort - agents needing attention float first.
    /// A stopped agent ranks last, whatever state it last held (#559).
    fn status_rank(shown: crate::app_state::ShownState) -> u8 {
        use knot_agents::AgentState;

        use crate::app_state::ShownState;
        match shown {
            ShownState::Live(AgentState::Error) => 0,
            ShownState::Live(AgentState::Input) => 1,
            ShownState::Live(AgentState::Running) => 2,
            ShownState::Live(AgentState::Idle) => 3,
            ShownState::NotRunning => 4,
        }
    }

    pub fn sorted(self, mut agents: Vec<DashboardAgent>) -> Vec<DashboardAgent> {
        match self {
            DashboardSort::Manual => agents,
            DashboardSort::Name => {
                agents.sort_by_key(|a| a.name.to_lowercase());
                agents
            }
            DashboardSort::Status => {
                agents.sort_by_key(|agent| Self::status_rank(agent.shown()));
                agents
            }
        }
    }
}

/// A dropdown button cycling through `DashboardSort` variants.
pub(crate) fn sort_picker(current: DashboardSort,
                          on_select: impl Fn(DashboardSort,
                             &mut gpui_kit::Window,
                             &mut gpui_kit::App)
                          + Clone
                          + 'static)
                          -> impl IntoElement {
    Button::new("dashboard-sort-picker")
        .label(current.label())
        .dropdown_caret(true)
        .ghost()
        .small()
        .dropdown_menu(move |mut menu, _, _| {
            for sort in [
                DashboardSort::Manual,
                DashboardSort::Name,
                DashboardSort::Status,
            ] {
                let on_select = on_select.clone();
                menu = menu.item(PopupMenuItem::new(sort.label()).on_click(
                    move |_, window, cx| {
                        on_select(sort, window, cx);
                    },
                ));
            }
            menu
        })
}

/// One agent card: avatar, name, status, folder name, and git diff stats.
fn agent_card(agent: &DashboardAgent, muted: gpui_kit::Hsla, palette: &'static StatusPalette,
              on_tap: impl Fn(Uuid, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static)
              -> impl IntoElement {
    let id = agent.id;
    let avatar = agent.avatar.clone();
    let name = agent.name.clone();
    let folder_name = agent.folder_name.clone();
    let header_title = agent.header_title.clone();
    let shown = agent.shown();
    let status = crate::app_state::status_label(shown, agent.session_limit.as_ref(), false);
    let limited = agent.state == knot_agents::AgentState::Error && agent.session_limit.is_some();
    let input_reason = agent.reason_line();
    let is_shell = agent.is_shell;
    let state = agent.state;
    let has_session = agent.has_session;
    let git_stats = agent.git_stats;
    let enabled = crate::dashboard_quick_prompt::field_state(agent)
                  != crate::dashboard_quick_prompt::FieldState::Disabled;
    let quick_prompt = agent.quick_prompt.clone();

    // A plain clickable container, not `Button` - `Button`'s "Normal Button"
    // sizing forces a fixed `h_8` height regardless of content unless an
    // explicit height is set, which clips/truncates a multi-line card.
    v_flex().id(gpui_kit::ElementId::from(format!("dashboard-agent-card-{id}")))
            .cursor_pointer()
            .w(px(CARD_WIDTH))
            .h(px(CARD_HEIGHT))
            .overflow_hidden()
            .justify_start()
            .gap_2()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(hsla(0., 0., 0.5, 0.12))
            .bg(hsla(0., 0., 0.5, 0.04))
            .child(h_flex().w_full()
                           .gap_2()
                           .items_start()
                           .child(div().text_xl().flex_shrink_0().child(avatar))
                           .child(v_flex().flex_1()
                                          .min_w_0()
                                          .gap_0p5()
                                          .child(div().font_semibold().child(name))
                                          .child(div().text_sm()
                                                      .text_color(rgb(palette.card_muted))
                                                      .overflow_hidden()
                                                      .whitespace_nowrap()
                                                      .text_ellipsis()
                                                      .child(single_line(&folder_name))))
                           // The same working indicator the sidebar row
                           // carries, from the same shared implementation,
                           // so the two surfaces cannot drift. It sits
                           // ahead of the status label rather than
                           // replacing it: the label names the state, the
                           // indicator animates while the agent works and
                           // goes blank when it is not running at all,
                           // which no colour of label says.
                           .child(div().flex_shrink_0()
                                       .child(crate::working_indicator::render(state, has_session, palette)))
                           .children((!is_shell).then(|| {
                                                    // A session limit is a badge, bold
                                                    // and red (#369).
                                                    if limited {
                                                        crate::app_state::session_limit_badge(status, palette)
                                                    }
                                                    else {
                                                        div().text_color(crate::app_state::shown_color(shown, palette)).child(status)
                                                    }
                                                    .text_sm()
                                                    .flex_shrink_0()
                                                })))
            .children((!header_title.is_empty()).then(|| {
                                                    div().text_sm()
                                                         .overflow_hidden()
                                                         .whitespace_nowrap()
                                                         .text_ellipsis()
                                                         .child(single_line(&header_title))
                                                }))
            // Why an agent showing "Awaiting input" is waiting (#344): a
            // permission request, or Autopilot's reading of its reply. One
            // line, in the status's colour, under the title it explains.
            .children(input_reason.map(|reason| {
                                      div().id(gpui_kit::ElementId::from(format!("dashboard-agent-reason-{id}")))
                                           .debug_selector(|| "dashboard-agent-input-reason".into())
                                           .text_sm()
                                           .text_color(crate::app_state::shown_color(shown, palette))
                                           .overflow_hidden()
                                           .whitespace_nowrap()
                                           .text_ellipsis()
                                           .child(single_line(&reason))
                                  }))
            .children(git_stats.filter(|stats| stats.files_changed > 0)
                               .map(|stats| {
                                   crate::app_state::diff_stats_row(&stats, muted, palette).text_xs()
                               }))
            // At the bottom of the card, whatever rows above it showed.
            .child(div().flex_1())
            .children(quick_prompt.map(|input| {
                // A click into the field is the field's; it must not also
                // open the agent, as a tap on the card does.
                div().id(gpui_kit::ElementId::from(format!("dashboard-quick-prompt-{id}")))
                     .w_full()
                     .on_click(|_: &ClickEvent, _, cx| cx.stop_propagation())
                     .child(Input::new(&input).small().disabled(!enabled))
            }))
            .on_click(move |_: &ClickEvent, window, cx| on_tap(id, window, cx))
}

/// The "Add Agent" tile, styled to match the card grid it sits in.
fn add_agent_tile(workspace_id: Uuid,
                  on_add_agent: impl Fn(Uuid, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static)
                  -> impl IntoElement {
    h_flex().id(gpui_kit::ElementId::from(format!("dashboard-add-agent-{workspace_id}")))
            .cursor_pointer()
            .w(px(CARD_WIDTH))
            .h(px(CARD_HEIGHT))
            .gap_2()
            .items_center()
            .justify_center()
            .rounded_lg()
            .border_1()
            .border_color(hsla(0., 0., 0.5, 0.12))
            .child(knot_core::l10n::t("dashboard.add_agent"))
            .on_click(move |_: &ClickEvent, window, cx| on_add_agent(workspace_id, window, cx))
}

/// One workspace's section: color bar + name (+ nav when global) + agent
/// grid, or an "No agents" empty state.
/// What a dashboard section does when the user acts on it.
///
/// A struct rather than three positional parameters: all three take
/// `(Uuid, &mut Window, &mut App)`, so passing them in the wrong order
/// compiled cleanly and swapped "open this agent" with "add an agent here".
pub(crate) struct WorkspaceSectionCallbacks<Tap, Nav, Add> {
    /// The user tapped an agent card - the agent's id.
    pub(crate) on_agent_tap:     Tap,
    /// The user tapped the section's own title - the workspace's id.
    pub(crate) on_workspace_nav: Nav,
    /// The user tapped the section's add button - the workspace's id.
    pub(crate) on_add_agent:     Add,
}

pub(crate) fn workspace_section<Tap, Nav, Add>(workspace: DashboardWorkspace, is_global: bool,
                                               muted: gpui_kit::Hsla,
                                               palette: &'static StatusPalette,
                                               callbacks: WorkspaceSectionCallbacks<Tap,
                                                                         Nav,
                                                                         Add>)
                                               -> impl IntoElement
    where Tap: Fn(Uuid, &mut gpui_kit::Window, &mut gpui_kit::App) + Clone + 'static,
          Nav: Fn(Uuid, &mut gpui_kit::Window, &mut gpui_kit::App) + Clone + 'static,
          Add: Fn(Uuid, &mut gpui_kit::Window, &mut gpui_kit::App) + Clone + 'static {
    let WorkspaceSectionCallbacks { on_agent_tap,
                                    on_workspace_nav,
                                    on_add_agent, } = callbacks;
    let color: gpui_kit::Hsla =
        gpui_kit::Rgba::try_from(workspace.color_hex.as_str()).map(Into::into)
                                                              .unwrap_or_else(|_| {
                                                                  consts::workspace_default_color().into()
                                                              });

    let title: gpui_kit::AnyElement = if is_global {
        let workspace_id = workspace.id;
        Button::new(gpui_kit::ElementId::from(format!(
            "dashboard-workspace-nav-{workspace_id}"
        )))
        .ghost()
        .label(workspace.name.clone())
        .on_click(move |_: &ClickEvent, window, cx| on_workspace_nav(workspace_id, window, cx))
        .into_any_element()
    }
    else {
        div().font_semibold()
             .text_lg()
             .child(workspace.name.clone())
             .into_any_element()
    };

    v_flex().w_full()
            .gap_3()
            .child(h_flex().gap_2p5()
                           .items_center()
                           .child(div().w(px(4.)).h(px(24.)).rounded(px(3.)).bg(color))
                           .child(title)
                           // The section's own summary (#10): the workspace
                           // dashboard's only one, since it has one section.
                           .children(crate::dashboard_summary::summary(
                               crate::dashboard_summary::status_counts(&workspace.agents),
                               palette,
                           )))
            .child(if workspace.agents.is_empty() {
                       div().pl_3()
                            .text_sm()
                            .text_color(rgb(palette.card_muted))
                            .child(knot_core::l10n::t("dashboard.no_agents"))
                            .into_any_element()
                   }
                   else {
                       h_flex().w_full()
                               .flex_wrap()
                               .gap(px(GRID_SPACING))
                               .children(workspace.agents.iter().map(|agent| {
                                                                    agent_card(agent, muted, palette, {
                                                                        let on_agent_tap =
                                                                            on_agent_tap.clone();
                                                                        move |id, window, cx| {
                                                                            on_agent_tap(id,
                                                                                         window, cx)
                                                                        }
                                                                    })
                                                                }))
                               .child(add_agent_tile(workspace.id, {
                                          let on_add_agent = on_add_agent.clone();
                                          move |id, window, cx| on_add_agent(id, window, cx)
                                      }))
                               .into_any_element()
                   })
}

#[cfg(test)]
mod tests;
