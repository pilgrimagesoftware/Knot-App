//! The `knot` binary.
//!
//! NOTE: no crate-wide `allow(dead_code)`. Anything unreachable carries its
//! own `#[allow(dead_code)]` and a comment saying why - grep `UNWIRED` for
//! the ported-but-not-yet-connected inventory, and `SUPERSEDED` for code a
//! newer path replaced.

mod about_window;
mod adapter_updates;
mod agent_config;
mod agent_editor;
mod agent_menu;
mod agent_menu_entries;
mod agent_processes;
mod app_bootstrap;
mod app_log;
mod app_state;
mod app_support;
mod app_updates;
mod appearance;
mod autopilot_decision_sheet;
mod broadcast_sheet;
mod bug_report;
mod capped_scroll;
mod codex_usage;
mod command_center;
mod commit_window;
mod composer_scan;
mod composer_style;
mod consts;
mod controls;
mod dashboard;
mod dashboard_quick_prompt;
mod dashboard_summary;
mod diff_stats;
mod external_tools;
mod file_search;
mod first_click;
mod fuzzy_score;
mod git_panel;
mod import_window;
mod in_window_menu;
mod keymap;
mod legacy_hook_logs;
mod library_window;
mod link_policy;
mod link_tooltip;
mod macos;
mod markdown_view;
mod mcp_credentials;
mod mcp_lifetime;
mod mcp_status;
mod menu_bar;
mod notification_click;
mod open_in;
mod openspec_changes;
mod panel_commands;
mod panel_session;
mod panel_state;
mod panel_view;
mod plan_view;
mod prompt_text;
mod pull_request_filter;
mod pull_request_groups;
mod pull_request_state;
mod quit_guard;
mod read_folders;
mod refresh_cache;
mod reply_markdown;
mod repository_trust;
mod schedule_text;
mod scheduled_starts;
mod settings_global;
mod settings_window;
mod startup_choice;
mod status_palette;
mod store_revision;
mod subagent_feed;
#[cfg(test)]
mod test_repo;
#[cfg(test)]
mod tests;
mod timestamp;
mod update_window;
mod view_menu;
mod window_actions;
mod window_menu;
mod window_options;
mod window_registry;
mod window_runtime;
mod working_indicator;
mod workspace_manager;
mod workspace_repos;
mod workspace_restore;
mod workspace_window;

fn main() {
    // The replace helper (#9, design D6) runs before anything else: it must
    // not open the log Knot is still writing, or start a UI.
    if app_updates::run_helper_if_asked() {
        return;
    }
    // Before anything writes to stderr, so nothing is lost to `/dev/null`.
    app_log::redirect_stderr_to_log();
    // Before anything builds a git runner: a Finder-launched app's PATH
    // names none of the places git may actually live.
    external_tools::configure();
    app_bootstrap::run();
}
