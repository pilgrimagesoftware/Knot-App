//! Unit tests for [`super`]: the schedule, announce-once, skip and the
//! security override, against a checker that answers from memory.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui_kit::TestAppContext;
use knot_update::{
    Advisory, AdvisoryId, CheckOutcome, Checked, Manifest, NetworkError, SignedFeed, UpdateError,
    Version,
};
use parking_lot::Mutex;
use tempfile::TempDir;

use super::announce;
use super::check::{self, Trigger, record};
use super::state::{AppUpdates, Checker, UpdateState};
use crate::consts::{APP_UPDATE_CHECK_INTERVAL, APP_UPDATE_FIRST_CHECK_DELAY};

mod install;
mod logging;

const MANIFEST: &[u8] = include_bytes!("../../../knot-update/tests/fixtures/latest.json");
const GHSA: &str = "GHSA-2c4v-9wx8-q3mp";

fn v(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

/// A verified result offering `offered` to `running`, with `advisories`
/// as `(id, fixed_in)`.
fn checked(running: &str, offered: &str, advisories: &[(&str, &str)]) -> CheckOutcome {
    let mut manifest = Manifest::parse(MANIFEST).expect("the fixture parses");
    manifest.version = v(offered);
    manifest.advisories =
        advisories.iter()
                  .map(|(id, fixed_in)| Advisory { id:       AdvisoryId::parse(id).expect("GHSA"),
                                                   fixed_in: v(fixed_in), })
                  .collect();
    let artifact = manifest.artifact_for("darwin-aarch64")
                           .expect("macOS")
                           .clone();
    let decision = knot_update::decide(&v(running), &manifest);
    CheckOutcome::Checked(Box::new(Checked { manifest,
                                             artifact,
                                             decision,
                                             stale: false,
                                             signed: signed() }))
}

/// The record a check keeps for the replace helper; nothing here reads it.
fn signed() -> SignedFeed {
    SignedFeed { manifest:  MANIFEST.to_vec(),
                 signature: String::new(), }
}

fn failure() -> knot_update::Result<CheckOutcome> {
    Err(UpdateError::Network(NetworkError::Status(500)))
}

/// Hands out queued outcomes, then up-to-date; counts calls.
#[derive(Default)]
struct FakeChecker {
    outcomes: Mutex<VecDeque<knot_update::Result<CheckOutcome>>>,
    calls:    AtomicUsize,
}

impl Checker for FakeChecker {
    fn check(&self, running: &Version) -> knot_update::Result<CheckOutcome> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.outcomes.lock().pop_front().unwrap_or_else(|| {
                                            Ok(checked(&running.to_string(),
                                                       &running.to_string(),
                                                       &[]))
                                        })
    }
}

struct Harness {
    _dir:    TempDir,
    store:   std::path::PathBuf,
    checker: Arc<FakeChecker>,
}

fn app(cx: &mut TestAppContext, configure: impl FnOnce(&mut knot_core::Settings)) -> Harness {
    let dir = TempDir::new().expect("a temporary settings root");
    let mut settings = knot_core::Settings::with_store_root(dir.path());
    configure(&mut settings);
    let checker = Arc::new(FakeChecker::default());
    let shared: Arc<dyn Checker> = checker.clone();
    cx.update(|cx| {
          gpui_kit::init(cx);
          crate::settings_global::install(settings, cx);
          cx.set_app_identity("com.example.knot-tests", "Knot");
          check::init(cx, v("1.46.1"), Some(shared));
      });
    Harness { store: dir.path().to_path_buf(),
              _dir: dir,
              checker }
}

fn calls(harness: &Harness) -> usize {
    harness.checker.calls.load(Ordering::SeqCst)
}

fn offer(running: &str, offered: &str, advisories: &[(&str, &str)]) -> knot_update::Offer {
    let CheckOutcome::Checked(checked) = checked(running, offered, advisories)
    else {
        unreachable!("checked() builds a Checked")
    };
    match checked.decision {
        knot_update::Decision::Available(offer) => offer,
        knot_update::Decision::UpToDate => panic!("{offered} isn't newer than {running}"),
    }
}

// Schedule (task 3.1).

#[gpui_kit::test]
fn the_first_check_runs_after_the_delay(cx: &mut TestAppContext) {
    let harness = app(cx, |_| {});
    cx.update(check::schedule);

    cx.executor()
      .advance_clock(APP_UPDATE_FIRST_CHECK_DELAY / 2);
    cx.run_until_parked();
    assert_eq!(calls(&harness), 0, "not before the delay");

    cx.executor().advance_clock(APP_UPDATE_FIRST_CHECK_DELAY);
    cx.run_until_parked();
    assert_eq!(calls(&harness), 1);
}

#[gpui_kit::test]
fn a_failed_check_is_retried_at_the_next_interval(cx: &mut TestAppContext) {
    let harness = app(cx, |_| {});
    harness.checker.outcomes.lock().push_back(failure());
    cx.update(check::schedule);

    cx.executor().advance_clock(APP_UPDATE_FIRST_CHECK_DELAY);
    cx.run_until_parked();
    assert!(cx.update(|cx| matches!(cx.global::<AppUpdates>().state(), UpdateState::Failed(_))));
    assert_eq!(cx.shown_system_notifications().len(),
               0,
               "a scheduled failure is quiet");

    cx.executor().advance_clock(APP_UPDATE_CHECK_INTERVAL);
    cx.run_until_parked();
    assert_eq!(calls(&harness), 2);
    assert!(cx.update(|cx| matches!(cx.global::<AppUpdates>().state(),
                                    UpdateState::UpToDate { .. })));
}

#[gpui_kit::test]
fn with_automatic_checks_off_no_request_is_made(cx: &mut TestAppContext) {
    let harness = app(cx, |settings| settings.auto_check_updates = false);
    cx.update(check::schedule);

    cx.executor()
      .advance_clock(APP_UPDATE_FIRST_CHECK_DELAY + APP_UPDATE_CHECK_INTERVAL * 3);
    cx.run_until_parked();

    assert_eq!(calls(&harness), 0);
}

#[gpui_kit::test]
fn a_check_on_request_runs_with_automatic_checks_off(cx: &mut TestAppContext) {
    let harness = app(cx, |settings| settings.auto_check_updates = false);

    cx.update(|cx| check::check_now(cx, Trigger::User));
    cx.run_until_parked();

    assert_eq!(calls(&harness), 1);
}

#[gpui_kit::test]
fn a_check_while_one_runs_is_ignored(cx: &mut TestAppContext) {
    let harness = app(cx, |_| {});

    cx.update(|cx| {
          check::check_now(cx, Trigger::User);
          assert!(cx.global::<AppUpdates>().busy());
          check::check_now(cx, Trigger::User);
      });
    cx.run_until_parked();

    assert_eq!(calls(&harness), 1);
    assert!(!cx.update(|cx| cx.global::<AppUpdates>().busy()));
}

// Announce once, skip, security (task 3.3).

#[gpui_kit::test]
fn a_scheduled_finding_is_announced_once(cx: &mut TestAppContext) {
    let _harness = app(cx, |_| {});
    cx.update(|cx| {
          record(cx, Trigger::Scheduled, Ok(checked("1.46.1", "1.47.0", &[])));
          record(cx, Trigger::Scheduled, Ok(checked("1.46.1", "1.47.0", &[])));
      });

    assert_eq!(cx.shown_system_notifications().len(), 1);
}

#[gpui_kit::test]
fn an_announced_version_stays_announced_after_a_restart(cx: &mut TestAppContext) {
    let harness = app(cx, |_| {});
    cx.update(|cx| record(cx, Trigger::Scheduled, Ok(checked("1.46.1", "1.47.0", &[]))));

    let reloaded = knot_core::Settings::load_from_root(&harness.store).expect("the store loads");

    assert_eq!(reloaded.announced_update_version.as_deref(), Some("1.47.0"));
}

#[gpui_kit::test]
fn a_finding_on_request_is_not_announced_later(cx: &mut TestAppContext) {
    let _harness = app(cx, |_| {});
    cx.update(|cx| {
          record(cx, Trigger::User, Ok(checked("1.46.1", "1.47.0", &[])));
          record(cx, Trigger::Scheduled, Ok(checked("1.46.1", "1.47.0", &[])));
      });

    assert_eq!(cx.shown_system_notifications().len(), 0);
}

#[gpui_kit::test]
fn with_notifications_off_none_is_raised_but_the_offer_is_kept(cx: &mut TestAppContext) {
    let _harness = app(cx, |settings| {
        settings.desktop_notifications_enabled = false;
    });
    cx.update(|cx| record(cx, Trigger::Scheduled, Ok(checked("1.46.1", "1.47.0", &[]))));

    assert_eq!(cx.shown_system_notifications().len(), 0);
    assert!(cx.update(|cx| matches!(cx.global::<AppUpdates>().state(), UpdateState::Available(_))));
}

#[gpui_kit::test]
fn a_skipped_version_is_not_announced(cx: &mut TestAppContext) {
    let _harness = app(cx, |_| {});
    cx.update(|cx| {
          check::skip_version(cx, &v("1.47.0"));
          record(cx, Trigger::Scheduled, Ok(checked("1.46.1", "1.47.0", &[])));
      });

    assert_eq!(cx.shown_system_notifications().len(), 0);
}

#[gpui_kit::test]
fn a_skip_survives_a_restart(cx: &mut TestAppContext) {
    let harness = app(cx, |_| {});
    cx.update(|cx| check::skip_version(cx, &v("1.47.0")));

    let reloaded = knot_core::Settings::load_from_root(&harness.store).expect("the store loads");

    assert_eq!(reloaded.skipped_update_version.as_deref(), Some("1.47.0"));
}

#[gpui_kit::test]
fn a_skipped_version_is_still_offered_on_request(cx: &mut TestAppContext) {
    let _harness = app(cx, |settings| {
        settings.skipped_update_version = Some("1.47.0".to_owned());
    });
    cx.update(|cx| record(cx, Trigger::User, Ok(checked("1.46.1", "1.47.0", &[]))));

    assert!(cx.update(|cx| matches!(cx.global::<AppUpdates>().state(), UpdateState::Available(_))));
}

#[gpui_kit::test]
fn a_version_newer_than_the_skipped_one_is_announced(cx: &mut TestAppContext) {
    let _harness = app(cx, |settings| {
        settings.skipped_update_version = Some("1.47.0".to_owned());
    });
    cx.update(|cx| record(cx, Trigger::Scheduled, Ok(checked("1.46.1", "1.47.1", &[]))));

    assert_eq!(cx.shown_system_notifications().len(), 1);
}

#[gpui_kit::test]
fn a_security_update_is_announced_even_when_skipped(cx: &mut TestAppContext) {
    // Skipped 1.48.0 when it listed no advisories and was announced; a
    // re-signed manifest now lists one fixed in 1.48.0.
    let _harness = app(cx, |settings| {
        settings.skipped_update_version = Some("1.48.0".to_owned());
        settings.announced_update_version = Some("1.48.0".to_owned());
    });
    cx.update(|cx| {
          record(cx,
                 Trigger::Scheduled,
                 Ok(checked("1.47.1", "1.48.0", &[(GHSA, "1.48.0")])));
      });

    let shown = cx.shown_system_notifications();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].title.as_ref(),
               knot_core::l10n::t("app_updates.notification_security_title"));
}

#[gpui_kit::test]
fn a_failed_scheduled_check_is_not_announced(cx: &mut TestAppContext) {
    let _harness = app(cx, |_| {});
    cx.update(|cx| record(cx, Trigger::Scheduled, failure()));

    assert_eq!(cx.shown_system_notifications().len(), 0);
}

#[test]
fn announcement_keys_cover_what_they_should() {
    let ordinary = offer("1.47.1", "1.48.0", &[]);
    let security = offer("1.47.1", "1.48.0", &[(GHSA, "1.48.0")]);

    assert!(!announce::covered(None, &ordinary));
    assert!(announce::covered(Some("1.48.0"), &ordinary));
    assert!(!announce::covered(Some("1.48.0"), &security),
            "an ordinary announcement doesn't cover a security one");
    assert!(announce::covered(Some("1.48.0+security"), &security));
    assert!(announce::covered(Some("1.48.0+security"), &ordinary),
            "a security announcement covers the same version's ordinary one");
    assert!(!announce::covered(Some("1.47.0"), &ordinary));
}

#[test]
fn skipping_mutes_ordinary_updates_only() {
    let ordinary = offer("1.47.1", "1.48.0", &[]);
    let security = offer("1.45.0", "1.48.0", &[(GHSA, "1.47.1")]);

    assert!(!announce::notifies(&ordinary, Some("1.48.0")));
    assert!(announce::notifies(&ordinary, Some("1.47.0")));
    assert!(announce::notifies(&security, Some("1.48.0")));
}

#[test]
fn the_notification_copy_resolves() {
    for key in ["app_updates.notification_title",
                "app_updates.notification_body",
                "app_updates.notification_security_title",
                "app_updates.notification_security_body"]
    {
        assert_ne!(knot_core::l10n::t(key), key, "{key} must resolve");
    }
    for key in ["app_updates.notification_body",
                "app_updates.notification_security_body"]
    {
        let body = knot_core::l10n::t_with(key, &[("version", "9.9.9")]);
        assert!(body.contains("9.9.9"), "{key}: {body}");
    }
}

// Menu (task 3.4).

#[gpui_kit::test]
fn check_for_updates_is_disabled_exactly_while_a_check_runs(cx: &mut TestAppContext) {
    let _harness = app(cx, |_| {});
    let busy = |cx: &mut gpui_kit::App| {
        cx.global::<crate::menu_bar::MenuBarState>()
          .snapshot
          .updates_busy
    };
    cx.update(|cx| {
          cx.set_global(crate::menu_bar::MenuBarState::default());
          check::check_now(cx, Trigger::User);
          assert!(busy(cx), "disabled while checking");
      });
    cx.run_until_parked();

    assert!(!cx.update(busy), "enabled again once the check ends");
}
