//! Running checks: on a schedule, on request, and recording the result.

use std::sync::Arc;

use gpui_kit::{App, BorrowAppContext, SystemNotification};
use knot_update::{
    CheckOutcome, Decision, Feed, HttpTransport, NotPublished, Offer, TrustedKeys, Version,
};

use super::state::{AppUpdates, Checker, UpdateState};
use super::{announce, log};
use crate::consts::{
    APP_UPDATE_CHECK_INTERVAL, APP_UPDATE_FIRST_CHECK_DELAY, APP_UPDATE_NOTIFICATION_TAG,
};

/// What started a check. A scheduled one stays quiet unless it finds
/// something to announce; one the user asked for always reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trigger {
    Scheduled,
    User,
}

/// Sets up the updater and starts the scheduled checks.
pub(crate) fn install(cx: &mut App) {
    let Ok(running) = Version::parse(crate::about_window::build_info::version())
    else {
        log::line("the running version isn't semver; not checking for updates");
        return;
    };
    let install_method = super::install_method::detect();
    log::line(format_args!("installed as {install_method:?}"));
    let checker = match TrustedKeys::builtin() {
        Ok(keys) => {
            Some(Arc::new(Feed::new(HttpTransport::feed(&running), keys)) as Arc<dyn Checker>)
        }
        Err(error) => {
            log::line(format_args!("not checking for updates: {error}"));
            None
        }
    };
    let installer = super::replace::installer(install_method, &running);
    init(cx, running, checker);
    cx.update_global::<AppUpdates, _>(|updates, _| {
          updates.install = install_method;
          updates.installer = installer;
      });
    super::replace::report_last_update(cx);
    schedule(cx);
}

/// Sets up the state with `checker`, if not already set up.
pub(super) fn init(cx: &mut App, running: Version, checker: Option<Arc<dyn Checker>>) {
    if !cx.has_global::<AppUpdates>() {
        cx.set_global(AppUpdates::new(running, checker));
    }
}

/// Checks after the first-check delay and then every interval, while
/// automatic checks are on. The setting is read at each tick, so turning it
/// off or on takes effect without a restart.
pub(super) fn schedule(cx: &mut App) {
    cx.spawn(async move |cx| {
          cx.background_executor()
            .timer(APP_UPDATE_FIRST_CHECK_DELAY)
            .await;
          loop {
              cx.update(|cx| {
                    if crate::settings_global::read(cx).auto_check_updates {
                        check_now(cx, Trigger::Scheduled);
                    }
                });
              cx.background_executor()
                .timer(APP_UPDATE_CHECK_INTERVAL)
                .await;
          }
      })
      .detach();
}

/// Starts a check, unless one is already running. Any setting: the user's
/// Check for Updates… runs with automatic checks off.
pub(crate) fn check_now(cx: &mut App, trigger: Trigger) {
    let Some(updates) = cx.try_global::<AppUpdates>()
    else {
        return;
    };
    let Some(checker) = updates.checker.clone()
    else {
        return;
    };
    if !updates.may_check() {
        return;
    }
    let running = updates.running.clone();
    cx.update_global::<AppUpdates, _>(|updates, _| updates.last_trigger = trigger);
    set_state(cx, UpdateState::Checking);
    let task = cx.background_executor()
                 .spawn(async move { checker.check(&running) });
    cx.spawn(async move |cx| {
          let outcome = task.await;
          cx.update(|cx| record(cx, trigger, outcome));
      })
      .detach();
}

/// Records a check's result: logged, kept for the update window, and
/// announced when [`announce`] says so.
pub(super) fn record(cx: &mut App, trigger: Trigger, outcome: knot_update::Result<CheckOutcome>) {
    let state = match outcome {
        Ok(CheckOutcome::NotPublished(reason)) => {
            log::line(match reason {
                          NotPublished::NoKeys => "no update key is built in; nothing to check",
                          NotPublished::NoFeed => "no update information is published",
                      });
            UpdateState::NotPublished
        }
        Ok(CheckOutcome::Checked(checked)) => {
            for rejected in &checked.manifest.rejected {
                log::line(rejected);
            }
            if checked.stale {
                log::line(format_args!("warning: the feed was published {}, over 60 days ago; \
                                        it may be frozen on an old release",
                                       checked.manifest.pub_date));
            }
            match &checked.decision {
                Decision::UpToDate => {
                    log::line(format_args!("up to date: {} is the latest",
                                           checked.manifest.version));
                    UpdateState::UpToDate { pub_date: checked.manifest.pub_date, }
                }
                Decision::Available(offer) => {
                    log::line(format_args!("{}{} is available",
                                           if offer.is_security() {
                                               "security update "
                                           }
                                           else {
                                               ""
                                           },
                                           offer.version));
                    announce(cx, offer, trigger);
                    UpdateState::Available(Arc::from(checked))
                }
            }
        }
        Err(error) => {
            log::line(format_args!("checking {} failed: {error}", knot_update::consts::FEED_URL));
            UpdateState::Failed(Arc::new(error))
        }
    };
    set_state(cx, state);
}

/// Moves to `state`, and keeps Check for Updates… disabled exactly while
/// the updater is busy. Windows observe the global to repaint.
pub(super) fn set_state(cx: &mut App, state: UpdateState) {
    cx.update_global::<AppUpdates, _>(|updates, _| updates.state = state);
    let busy = cx.global::<AppUpdates>().busy();
    crate::menu_bar::refresh_menu_bar_updates(busy, cx);
}

/// Marks `offer` announced, and raises the notification for a scheduled
/// check that finds it first. A version the user found by asking counts as
/// announced too: they have seen it.
fn announce(cx: &mut App, offer: &Offer, trigger: Trigger) {
    let settings = crate::settings_global::read(cx);
    if announce::covered(settings.announced_update_version.as_deref(), offer) {
        return;
    }
    let key = announce::key(offer);
    persist(cx, |settings| {
        settings.announced_update_version = Some(key.clone());
    });
    let notify = trigger == Trigger::Scheduled
                 && announce::notifies(offer, settings.skipped_update_version.as_deref())
                 && settings.desktop_notifications_enabled;
    if !notify {
        return;
    }
    let (title, body) = if offer.is_security() {
        ("app_updates.notification_security_title", "app_updates.notification_security_body")
    }
    else {
        ("app_updates.notification_title", "app_updates.notification_body")
    };
    let version = offer.version.to_string();
    cx.show_system_notification(SystemNotification {
          tag:     APP_UPDATE_NOTIFICATION_TAG.into(),
          title:   knot_core::l10n::t(title).into(),
          body:    knot_core::l10n::t_with(body, &[("version", &version)]).into(),
          actions: Vec::new(),
      });
}

/// Skip This Version: `version` is no longer announced, unless a check
/// finds it to be a security update.
pub(crate) fn skip_version(cx: &mut App, version: &Version) {
    let version = version.to_string();
    log::line(format_args!("skipping {version}"));
    persist(cx, |settings| {
        settings.skipped_update_version = Some(version.clone());
    });
}

/// Applies `change` to the settings and saves the preferences document.
fn persist(cx: &App, change: impl FnMut(&mut knot_core::Settings)) {
    let settings = crate::settings_global::write(cx, change);
    if let Err(error) = settings.persist_preferences() {
        log::line(format_args!("saving the update settings failed: {error}"));
    }
}

/// Puts the updater in the middle of a check, for other modules' tests of
/// what a running check disables.
#[cfg(test)]
pub(crate) fn start_checking_for_test(cx: &mut App) {
    init(cx, Version::new(1, 46, 1), None);
    set_state(cx, UpdateState::Checking);
}
