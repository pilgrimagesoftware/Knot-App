//! Help > Report an Issue opens Postillion's dialog on the active window.
//! `gh` is looked for on an empty path, so nothing here reaches GitHub.

use gpui_kit::component::{Root, WindowExt};
use gpui_kit::{
    AnyWindowHandle, AppContext, Context, IntoElement, Render, Styled, TestAppContext, Window,
    WindowOptions, div,
};

use crate::app_bootstrap::ReportIssue;
use crate::bug_report::{context, lookup, register_report_issue_action_with};

struct Blank;

impl Render for Blank {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn app_with_one_window(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.update(|cx| {
          gpui_kit::init(cx);
          register_report_issue_action_with(String::new, cx);
          cx.open_window(WindowOptions::default(), |window, cx| {
                window.activate_window();
                let view = cx.new(|_| Blank);
                cx.new(|cx| Root::new(view, window, cx))
            })
            .expect("failed to open the test window")
            .into()
      })
}

#[gpui_kit::test]
fn the_menu_item_opens_one_dialog_on_the_active_window(cx: &mut TestAppContext) {
    let handle = app_with_one_window(cx);

    for _ in 0..2 {
        cx.dispatch_action(handle, ReportIssue);
        cx.run_until_parked();
    }

    let open = cx.update_window(handle, |_, window, cx| {
                     let open = window.has_active_dialog(cx);
                     window.close_dialog(cx);
                     (open, window.has_active_dialog(cx))
                 })
                 .expect("the window went away");
    assert_eq!(open, (true, false), "expected exactly one dialog");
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
