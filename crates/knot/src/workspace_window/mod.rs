//! The workspace window - one window per workspace, holding that workspace's
//! agents, their terminal or panel sessions, and the views over them.
//!
//! `window` holds the entity itself; every other module here hangs an `impl`
//! off it for one concern - `sessions` for the PTYs, `panel` for the ACP side,
//! `render` for the element tree, `repaint` for the poll that drives it.

mod activation;
mod agent_info;
mod agent_row;
mod agents;
#[cfg(test)]
mod app_menu_terminal_tests;
#[cfg(test)]
mod app_menu_tests;
pub(crate) mod artifact_panel;
mod autopilot;
#[cfg(test)]
mod autopilot_tests;
mod bench;
mod bench_popover;
mod changes_counts;
mod changes_tab;
mod chrome;
mod codex_usage_refresh;
mod creation;
#[cfg(test)]
mod creation_tests;
mod dashboard_prompts;
mod file_finder;
mod fresh_context;
mod fresh_sessions;
#[cfg(test)]
mod git_folder_tests;
mod git_panel;
mod git_panel_state;
mod handoff;
#[cfg(test)]
mod handoff_tests;
mod hold;
pub(crate) mod idle;
#[cfg(test)]
mod inbox_nudge_tests;
mod issue_filter;
mod issues_view;
mod key_hints;
#[cfg(test)]
mod key_hints_tests;
mod layout;
#[cfg(test)]
mod layout_companion_tests;
#[cfg(test)]
mod layout_focus_tests;
#[cfg(test)]
mod layout_hold_tests;
#[cfg(test)]
mod layout_menu_tests;
#[cfg(test)]
mod layout_panes_tests;
#[cfg(test)]
mod layout_removal_tests;
mod layout_select;
#[cfg(test)]
mod layout_select_tests;
#[cfg(test)]
mod layout_test_support;
#[cfg(test)]
mod layout_tests;
mod mcp_confirmations;
#[cfg(test)]
mod mcp_credentials_tests;
#[cfg(test)]
mod mcp_handover_tests;
pub(crate) mod mcp_panel;
#[cfg(test)]
mod menu_alternates_tests;
mod menus;
#[cfg(test)]
mod merge_badge_tests;
mod notifications;
mod open;
mod open_route;
mod openspec_view;
pub(crate) mod pane_focus;
pub(crate) mod panel;
mod panel_activity;
mod process_actions;
mod processes;
pub(crate) mod prompt_queue;
mod pull_requests;
mod pull_requests_actions;
mod pull_requests_view;
mod quick_prompt;
mod render;
mod repaint;
#[cfg(test)]
mod restart_tests;
pub(crate) mod scheduling;
#[cfg(test)]
mod send_prompt_tests;
mod session_limits;
mod sessions;
mod shortcuts;
#[cfg(test)]
mod shortcuts_tests;
mod sidebar_drag;
mod sidebar_layout;
#[cfg(test)]
mod single_adapter_tests;
#[cfg(test)]
mod status_dot_tests;
#[cfg(test)]
mod status_repaint_tests;
#[cfg(test)]
mod steer_tests;
pub(crate) mod terminal_font;
mod terminal_pane;
mod title;
mod view_mode;
mod window;
mod window_drop;
mod work_items;

// Re-exported so the rest of the crate keeps reaching these by
// `workspace_window::<name>`, as it did when they lived here.
pub(crate) use chrome::*;
pub(crate) use menus::*;
pub(crate) use open_route::OpenRoute;
pub(crate) use sidebar_drag::AgentRowDrag;
#[cfg(test)]
pub(crate) use sidebar_drag::drop_gap;
#[cfg(test)]
pub(crate) use sidebar_drag::drop_line_edge;
// The gap arithmetic, for `tests/workspace_window_agent_drag.rs`.
#[cfg(test)]
pub(crate) use sidebar_drag::{AgentRowFlags, DropEdge};
pub(crate) use sidebar_layout::sidebar_is_compact;
pub(crate) use title::workspace_title;
pub(crate) use view_mode::WorkspaceViewMode;
pub(crate) use window::WorkspaceWindow;
