//! What the update window shows in each state (task 3.6): text, links and
//! choices, per install method.

use std::sync::Arc;

use knot_update::{
    Advisory, AdvisoryId, Checked, Manifest, NetworkError, SignedFeed, UpdateError, Version,
};

use super::{Choice, Content, content};
use crate::app_updates::{AppUpdates, InstallMethod, UpdateState};

const MANIFEST: &[u8] = include_bytes!("../../../../knot-update/tests/fixtures/latest.json");
const GHSA_FIXED_LATER: &str = "GHSA-2c4v-9wx8-q3mp";
const GHSA_FIXED_ALREADY: &str = "GHSA-3f5g-8hj7-r4vw";

fn v(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

fn available(running: &str, advisories: &[(&str, &str)]) -> UpdateState {
    let mut manifest = Manifest::parse(MANIFEST).expect("the fixture parses");
    manifest.advisories =
        advisories.iter()
                  .map(|(id, fixed_in)| Advisory { id:       AdvisoryId::parse(id).expect("GHSA"),
                                                   fixed_in: v(fixed_in), })
                  .collect();
    let artifact = manifest.artifact_for("darwin-aarch64")
                           .expect("macOS")
                           .clone();
    let decision = knot_update::decide(&v(running), &manifest);
    UpdateState::Available(Arc::new(Checked { manifest,
                                              artifact,
                                              decision,
                                              stale: false,
                                              signed: SignedFeed { manifest:  MANIFEST.to_vec(),
                                                                   signature: String::new(), } }))
}

fn shown(state: UpdateState, install: InstallMethod, requested: bool) -> Content {
    content(&AppUpdates::for_test(v("1.46.1"), state, install, requested))
}

/// Every line resolved from the catalog: no raw `update_window.` key shows.
fn assert_localized(content: &Content) {
    for line in std::iter::once(&content.headline).chain(&content.details) {
        assert!(!line.contains("update_window."), "unresolved: {line}");
        assert!(!line.contains("%{"), "a placeholder survived: {line}");
    }
}

#[test]
fn an_ordinary_update_offers_install_later_and_skip() {
    let content = shown(available("1.46.1", &[]), InstallMethod::InPlace, false);

    assert_localized(&content);
    assert!(content.headline.contains("1.47.0"));
    assert!(content.details[0].contains("1.46.1"),
            "names the running version");
    assert_eq!(content.choices,
               [Choice::Install, Choice::RemindLater, Choice::Skip]);
    assert!(!content.security);
    assert_eq!(content.notes_url.as_deref(),
               Some("https://github.com/pilgrimagesoftware/Knot-App/releases/tag/v1.47.0"));
}

#[test]
fn a_security_update_lists_open_advisories_and_cannot_be_skipped() {
    let content = shown(available("1.46.1",
                                  &[(GHSA_FIXED_LATER, "1.46.2"), (GHSA_FIXED_ALREADY, "1.46.0")]),
                        InstallMethod::InPlace,
                        false);

    assert_localized(&content);
    assert!(content.security);
    assert_eq!(content.advisories,
               [GHSA_FIXED_LATER],
               "only advisories not yet fixed");
    assert!(!content.choices.contains(&Choice::Skip));
}

#[test]
fn homebrew_shows_the_command_and_no_install() {
    let content = shown(available("1.46.1", &[]), InstallMethod::Homebrew, false);

    assert!(content.brew_command);
    assert!(!content.choices.contains(&Choice::Install));
    assert!(content.choices.contains(&Choice::OpenReleasePage));
}

#[test]
fn linux_and_windows_download_from_the_release_page() {
    let content = shown(available("1.46.1", &[]), InstallMethod::ReleasePage, false);

    assert_eq!(content.choices[0], Choice::Download);
    assert_eq!(content.release_page,
               "https://github.com/pilgrimagesoftware/Knot-App/releases/tag/v1.47.0");
}

#[test]
fn the_publication_date_shows_on_results_the_user_asked_for() {
    let asked = shown(available("1.46.1", &[]), InstallMethod::InPlace, true);
    let scheduled = shown(available("1.46.1", &[]), InstallMethod::InPlace, false);

    assert!(asked.details.iter().any(|line| line.contains("2026-12-15")),
            "{:?}",
            asked.details);
    assert!(!scheduled.details
                      .iter()
                      .any(|line| line.contains("2026-12-15")));
}

#[test]
fn up_to_date_names_the_running_version() {
    let pub_date = time::macros::datetime!(2026-12-15 17:00 UTC);
    let content = shown(UpdateState::UpToDate { pub_date },
                        InstallMethod::InPlace,
                        true);

    assert_localized(&content);
    assert!(content.details[0].contains("1.46.1"));
    assert!(content.details
                   .iter()
                   .any(|line| line.contains("2026-12-15")));
    assert_eq!(content.choices, [Choice::Close]);
}

#[test]
fn no_feed_is_said_plainly_not_as_an_error() {
    let content = shown(UpdateState::NotPublished, InstallMethod::InPlace, true);

    assert_localized(&content);
    assert_eq!(content.headline,
               knot_core::l10n::t("update_window.not_published"));
    assert_eq!(content.choices, [Choice::Close]);
}

#[test]
fn a_failure_says_why_and_offers_the_release_page() {
    let error = Arc::new(UpdateError::Network(NetworkError::Status(503)));
    let content = shown(UpdateState::Failed(error), InstallMethod::InPlace, true);

    assert_localized(&content);
    assert!(content.details[0].contains("503"), "{:?}", content.details);
    assert_eq!(content.choices, [Choice::OpenReleasePage, Choice::Close]);
    assert_eq!(content.release_page, crate::consts::RELEASES_LATEST_URL);
}

#[test]
fn checking_shows_progress_and_close() {
    let content = shown(UpdateState::Checking, InstallMethod::InPlace, true);

    assert_localized(&content);
    assert_eq!(content.headline,
               knot_core::l10n::t("update_window.checking"));
}

#[test]
fn every_window_key_resolves() {
    for key in ["update_window.title",
                "update_window.checking",
                "update_window.up_to_date",
                "update_window.up_to_date_detail",
                "update_window.not_published",
                "update_window.not_published_detail",
                "update_window.failed",
                "update_window.failed_detail",
                "update_window.available",
                "update_window.security_available",
                "update_window.running",
                "update_window.published",
                "update_window.security_label",
                "update_window.release_notes",
                "update_window.brew_hint",
                "update_window.copy_command",
                "update_window.install",
                "update_window.download",
                "update_window.open_release_page",
                "update_window.remind_later",
                "update_window.skip",
                "update_window.close"]
    {
        assert_ne!(knot_core::l10n::t(key),
                   key,
                   "{key} is missing from the catalog");
    }
}

// Install in place (task 4.4).

fn checked_offer() -> Arc<Checked> {
    match available("1.46.1", &[]) {
        UpdateState::Available(checked) => checked,
        _ => unreachable!("available() builds an offer"),
    }
}

#[test]
fn preparing_names_the_version_and_offers_only_close() {
    let content = shown(UpdateState::Preparing(checked_offer()),
                        InstallMethod::InPlace,
                        true);
    assert_localized(&content);
    assert!(content.headline.contains("1.47.0"));
    assert_eq!(content.choices, [Choice::Close]);
}

#[test]
fn a_staged_update_offers_install_and_restart_or_later() {
    let staged = crate::app_updates::Staged { staging:
                                                  "/Applications/.Knot.app.update-1.47.0".into(),
                                              version: v("1.47.0"), };
    let content = shown(UpdateState::Ready { checked: checked_offer(),
                                             staged },
                        InstallMethod::InPlace,
                        false);
    assert_localized(&content);
    assert!(content.headline.contains("1.47.0"));
    assert_eq!(content.choices, [Choice::Restart, Choice::RemindLater]);
}

#[test]
fn a_failed_install_keeps_the_running_version_and_offers_the_release_page() {
    let reason = UpdateError::NotWritable { path: "/Applications".into(), }.to_string();
    let content = shown(UpdateState::InstallFailed(reason),
                        InstallMethod::InPlace,
                        false);
    assert_localized(&content);
    assert!(content.details[0].contains("1.46.1"),
            "names the copy still installed");
    assert!(content.details[0].contains("/Applications"), "says why");
    assert_eq!(content.choices, [Choice::OpenReleasePage, Choice::Close]);
}
