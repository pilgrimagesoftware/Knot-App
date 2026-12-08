//! Catalog coverage for the window-level chrome: About, bug report, View and
//! Window menus, and the sidebar status dot.

/// Every word the About window shows comes from the catalog, so a missing
/// key would ship the key string itself where the version, copyright or a
/// credit line belongs.
#[test]
fn about_window_labels_resolve() {
    for key in ["about.title",
                "about.version_label",
                "about.build_label",
                "about.commit_unknown",
                "about.copy_details",
                "about.close",
                "about.copyright",
                "about.derived_from",
                "about.credits.author",
                "about.credits.license",
                "about.credits.built_with",
                "about.credits.toolkit",
                "about.credits.terminal",
                "about.credits.fonts"]
    {
        assert_ne!(knot_core::l10n::t(key),
                   key,
                   "{key} is missing from the catalog");
    }
}

/// Every word the bug-report dialog and its menu item show, per
/// `bug-reporting`'s localization requirement. A missing key would ship the
/// key string itself as a label, a route line or a status message.
#[test]
fn report_issue_labels_resolve() {
    use postillion::ui::keys::*;

    for key in ["menu.help.report_issue",
                TITLE,
                KIND_LABEL,
                DIAGNOSTICS_LABEL,
                DIAGNOSTICS_HINT,
                LOGS_LABEL,
                SCREENSHOTS_LABEL,
                SUBJECT_LABEL,
                SUBJECT_PLACEHOLDER,
                DESCRIPTION_LABEL,
                DESCRIPTION_PLACEHOLDER,
                CANCEL,
                REPORT,
                REPORTING,
                ROUTE_CHECKING,
                ROUTE_GH,
                ROUTE_BROWSER,
                ROUTE_UNAVAILABLE,
                FILED,
                FILED_TITLE,
                FALLBACK,
                FAILED,
                SCREENSHOTS_HEADING,
                SCREENSHOTS_BODY_NOTE,
                SCREENSHOTS_ADD,
                SCREENSHOTS_REMOVE,
                SCREENSHOTS_SKIPPED,
                FILED_SCREENSHOTS,
                FILED_SCREENSHOTS_BY_HAND,
                LOGS_HEADING,
                LOGS_BY_HAND,
                LOGS_UNREADABLE,
                BROWSER_FILES_BY_HAND,
                TRUNCATED,
                DISCARD_TITLE,
                DISCARD_DETAIL,
                DISCARD_KEEP,
                DISCARD_CONFIRM,
                PUBLIC_NOTE,
                OPEN_FAILED,
                FAILED_AND_OPEN_FAILED,
                COPIED,
                ROUTE_BROWSER_LOGS,
                LOGS_HINT,
                SCREENSHOTS_HINT,
                "report_issue.kind.bug",
                "report_issue.kind.feature",
                "report_issue.feature_subject_placeholder",
                "report_issue.feature_description_placeholder",
                "report_issue.diagnostics.app",
                "report_issue.diagnostics.os",
                "report_issue.diagnostics.arch",
                "report_issue.logs.app",
                "report_issue.logs.mcp"]
    {
        assert!(crate::bug_report::lookup(key).is_some(), "{key} is missing");
    }
}

/// The View menu's labels (`app-menu`).
#[test]
fn view_menu_labels_resolve() {
    for key in ["menu.view.dashboard",
                "menu.view.pull_requests",
                "menu.view.focus_agent_input",
                "menu.view.jump_to_bottom",
                "menu.view.collapse_all_tool_calls",
                "menu.view.select_agent"]
    {
        let value = knot_core::l10n::t(key);
        assert_ne!(value, key, "{key} is missing from the catalog");
        assert!(!value.is_empty(), "{key} resolves to an empty string");
    }
}

/// The window title and the one error the sidebar can show, neither of
/// which is reachable from a label lookup.
/// The Window menu's own items. A missing key here ships the key string as a
/// menu label, in the one menu a user goes to when they have lost a window.
#[test]
fn window_menu_labels_resolve() {
    for key in ["menu.window.command_center", "menu.window.workspaces"] {
        assert_ne!(knot_core::l10n::t(key),
                   key,
                   "{key} is missing from the catalog");
    }
}

#[test]
fn window_chrome_labels_resolve() {
    for key in ["broadcast.window_title",
                "workspace.name_placeholder",
                "workspace.missing",
                "workspace.choose_agent"]
    {
        assert_ne!(knot_core::l10n::t(key),
                   key,
                   "{key} is missing from the catalog");
    }

    let error = knot_core::l10n::t_with("sidebar.width_error", &[("error", "disk full")]);
    assert!(error.contains("disk full"),
            "the width error must say what failed: {error}");
    assert!(!error.contains("%{error}"));
}

/// The sidebar status dot's idle tooltip (#582). A missing key would ship
/// the key string itself as the tooltip.
#[test]
fn status_dot_tooltip_resolves() {
    assert_ne!(knot_core::l10n::t("sidebar.status_idle_since"),
               "sidebar.status_idle_since",
               "sidebar.status_idle_since is missing from the catalog");
}
