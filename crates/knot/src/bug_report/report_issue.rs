//! The `ReportIssue` action and the context it opens Postillion's dialog with.

use gpui_kit::App;
use gpui_kit::component::WindowExt;
use postillion::ui::{self, Diagnostic, Kind, ReportContext};
use postillion::{Config, LogSource};

use crate::app_bootstrap::ReportIssue;

/// Registers the `ReportIssue` handler.
pub(crate) fn register_report_issue_action(cx: &mut App) {
    register_report_issue_action_with(knot_core::exec_path::search_path, cx);
}

/// [`register_report_issue_action`], looking for `gh` on a supplied path.
pub(crate) fn register_report_issue_action_with(gh_path: fn() -> String, cx: &mut App) {
    cx.on_action(move |_: &ReportIssue, cx| {
          let collect = cx.background_executor()
                          .spawn(async { super::diagnostics::collect() });
          // Spawning also leaves the window update the menu dispatch runs in,
          // which `ui::open` must be outside of.
          cx.spawn(async move |cx| {
                let diagnostics = collect.await;
                cx.update(|cx| open(context(diagnostics, gh_path), cx));
            })
            .detach();
      });
}

/// Opens the dialog on the active window, unless one is already up there, so a
/// second menu pick does not stack a second report.
fn open(context: Option<ReportContext>, cx: &mut App) {
    let busy = cx.active_window().is_some_and(|window| {
                                     window.update(cx, |_, window, cx| window.has_active_dialog(cx))
                                           .unwrap_or(false)
                                 });
    if let Some(context) = context
       && !busy
    {
        ui::open(cx, context, None);
    }
}

/// Knot's text for a Postillion key; `None` keeps Postillion's English. The
/// catalog answers a missing key with the key itself, behind the locale.
pub(crate) fn lookup(key: &str) -> Option<String> {
    let text = knot_core::l10n::t(key);
    (text != key && !text.ends_with(&format!(".{key}"))).then_some(text)
}

/// What Knot hands the dialog. `None` only if `KNOT_REPO` is not a valid
/// `owner/name`, which a test rules out.
pub(crate) fn context(diagnostics: Vec<Diagnostic>, gh_path: fn() -> String)
                      -> Option<ReportContext> {
    let t = knot_core::l10n::t;
    let kind = |name: &str, label: &str| Kind { name: t(name),
                                                label: Some(label.to_owned()),
                                                ..Kind::default() };
    let log = |name: &str, copy_name: &str, path| LogSource { name: t(name),
                                                              copy_name: copy_name.to_owned(),
                                                              path };
    let feature = Kind { subject_placeholder: Some(t("report_issue.feature_subject_placeholder")),
                         description_placeholder: Some(t("report_issue.feature_description_placeholder")),
                         no_logs: true,
                         ..kind("report_issue.kind.feature", "enhancement") };
    let mcp_log = knot_core::log_dir().map(|dir| dir.join(knot_mcp::LOG_FILE_NAME));

    Some(ReportContext { config: Config::new(knot_core::consts::KNOT_REPO).ok()?,
                         diagnostics,
                         label: Some("bug".to_owned()),
                         kinds: vec![kind("report_issue.kind.bug", "bug"), feature],
                         logs: vec![log("report_issue.logs.app",
                                        "knot-application.log",
                                        crate::app_log::app_log_path()),
                                    log("report_issue.logs.mcp",
                                        "knot-mcp-server.log",
                                        mcp_log),],
                         gh_path,
                         lookup: Some(lookup),
                         reveal: Some(crate::open_in::reveal_path) })
}
