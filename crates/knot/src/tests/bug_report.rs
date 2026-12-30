//! Help > Report an Issue opens Postillion's report window.
//! `gh` is looked for on an empty path, so nothing here reaches GitHub.

use gpui_kit::component::Root;
use gpui_kit::{
    AnyWindowHandle, AppContext, Context, IntoElement, Render, Styled, TestAppContext, Window,
    WindowOptions, div,
};
use knot_mcp::{CredentialKind, Secret};
use postillion::{LogSource, Report, logs};

use crate::app_bootstrap::ReportIssue;
use crate::bug_report::{context, lookup, register_report_issue_action_with};
use crate::tests::support::opened;

struct Blank;

impl Render for Blank {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn app_with_one_window(cx: &mut TestAppContext) -> AnyWindowHandle {
    opened(cx.update(|cx| {
                 gpui_kit::init(cx);
                 register_report_issue_action_with(String::new, cx);
                 cx.open_window(WindowOptions::default(), |window, cx| {
                       window.activate_window();
                       let view = cx.new(|_| Blank);
                       cx.new(|cx| Root::new(view, window, cx))
                   })
             }),
           cx).into()
}

#[gpui_kit::test]
fn the_menu_item_opens_one_report_window(cx: &mut TestAppContext) {
    let handle = app_with_one_window(cx);

    for _ in 0..2 {
        cx.dispatch_action(handle, ReportIssue);
        cx.run_until_parked();
    }

    assert_eq!(cx.windows().len(), 2, "expected exactly one report window");
}

#[test]
fn a_knot_credential_does_not_survive_the_report_text() {
    let secret = Secret::generate(CredentialKind::Client);
    let config = context(Vec::new(), String::new).expect("the context builds")
                                                 .config;
    let report = Report { title: format!("sent {}", secret.expose()),
                          description: format!("got {} back", secret.expose()),
                          scrub_rules: config.scrub_rules,
                          ..Report::default() };

    let prepared = report.prepared(&config.features, None);

    assert_eq!((prepared.title.as_str(), prepared.description.as_str()),
               ("sent <knot-credential>", "got <knot-credential> back"));
}

#[test]
fn a_knot_credential_does_not_survive_an_attached_log() {
    let secret = Secret::generate(CredentialKind::Client);
    let path = std::env::temp_dir().join(format!("knot-report-scrub-{}.log", std::process::id()));
    std::fs::write(&path, format!("client sent {} to /mcp\n", secret.expose()))
        .expect("failed to write the test log");
    let context = context(Vec::new(), String::new).expect("the context builds");
    let source = LogSource { name:      "Log".to_owned(),
                             copy_name: "knot.log".to_owned(),
                             path:      Some(path.clone()), };

    let attached = logs::read(&source, None, &context.config.scrub_rules);
    std::fs::remove_file(path).ok();

    assert_eq!(attached.text.as_deref().map(str::trim_end),
               Some("client sent <knot-credential> to /mcp"));
}

#[test]
fn knot_files_bugs_with_logs_and_features_without() {
    let context = context(Vec::new(), String::new).expect("KNOT_REPO is a valid owner/name");

    assert_eq!(context.report("s".into(), "d".into(), 0).label.as_deref(),
               Some("bug"));
    assert_eq!(context.report("s".into(), "d".into(), 1).label.as_deref(),
               Some("enhancement"));
    assert!(context.offers_logs(0) && !context.offers_logs(1));
}

#[test]
fn a_missing_key_leaves_postillion_its_english() {
    assert_eq!(lookup("report_issue.no_such_key"), None);
}
