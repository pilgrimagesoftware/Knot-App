//! Every check result goes to the application log (task 3.8). Install
//! outcomes are asserted beside their tests in `install.rs`.

use super::*;
use crate::app_updates::log::take_for_test;

fn logged_after(cx: &mut TestAppContext, outcome: knot_update::Result<CheckOutcome>)
                -> Vec<String> {
    let _harness = app(cx, |_| {});
    take_for_test();
    cx.update(|cx| record(cx, Trigger::User, outcome));
    take_for_test()
}

#[gpui_kit::test]
fn an_offer_is_logged_with_its_version(cx: &mut TestAppContext) {
    let lines = logged_after(cx, Ok(checked("1.46.1", "1.47.0", &[])));
    assert!(lines.iter()
                 .any(|line| line.contains("1.47.0 is available")),
            "{lines:?}");
}

#[gpui_kit::test]
fn up_to_date_is_logged(cx: &mut TestAppContext) {
    let lines = logged_after(cx, Ok(checked("1.47.0", "1.47.0", &[])));
    assert!(lines.iter().any(|line| line.starts_with("up to date")),
            "{lines:?}");
}

#[gpui_kit::test]
fn a_failure_is_logged_with_the_feed(cx: &mut TestAppContext) {
    let lines = logged_after(cx, failure());
    assert!(lines.iter().any(|line| line.contains("failed")
                                    && line.contains(knot_update::consts::FEED_URL)),
            "{lines:?}");
}

#[gpui_kit::test]
fn an_unpublished_feed_is_logged(cx: &mut TestAppContext) {
    let lines = logged_after(cx,
                             Ok(CheckOutcome::NotPublished(knot_update::NotPublished::NoFeed)));
    assert_eq!(lines.len(), 1, "{lines:?}");
}
