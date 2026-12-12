//! What the update window shows for each updater state, as data, so every
//! state's text and choices are tested without drawing.

use knot_update::Decision;
use time::OffsetDateTime;
use time::macros::format_description;

use crate::app_updates::{AppUpdates, InstallMethod, UpdateState};
use crate::consts::RELEASES_LATEST_URL;

/// A choice at the bottom of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    /// Download and verify in place (macOS, not Homebrew).
    Install,
    /// Quit through the quit warning and swap in the staged bundle.
    Restart,
    /// Linux and Windows: the release page is the download.
    Download,
    OpenReleasePage,
    RemindLater,
    /// Never offered for a security update.
    Skip,
    Close,
}

/// Everything the window draws, already localized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Content {
    pub(super) headline:     String,
    pub(super) details:      Vec<String>,
    /// The release notes link, checked by `knot-update` to be a release page.
    pub(super) notes_url:    Option<String>,
    pub(super) security:     bool,
    /// Only advisories the running version isn't fixed for.
    pub(super) advisories:   Vec<String>,
    /// Show `brew upgrade --cask knot-ai` with a copy control.
    pub(super) brew_command: bool,
    /// What Open Release Page and Download open.
    pub(super) release_page: String,
    pub(super) choices:      Vec<Choice>,
}

/// The content for `updates`' current state.
pub(super) fn content(updates: &AppUpdates) -> Content {
    let running = updates.running().to_string();
    let requested = updates.last_check_was_requested();
    let mut content = Content { headline:     String::new(),
                                details:      Vec::new(),
                                notes_url:    None,
                                security:     false,
                                advisories:   Vec::new(),
                                brew_command: false,
                                release_page: RELEASES_LATEST_URL.to_owned(),
                                choices:      vec![Choice::Close], };
    match updates.state() {
        UpdateState::Idle | UpdateState::Checking => {
            content.headline = knot_core::l10n::t("update_window.checking");
        }
        UpdateState::NotPublished => {
            content.headline = knot_core::l10n::t("update_window.not_published");
            content.details = vec![knot_core::l10n::t_with("update_window.not_published_detail",
                                                           &[("version", &running)])];
        }
        UpdateState::UpToDate { pub_date } => {
            content.headline = knot_core::l10n::t("update_window.up_to_date");
            content.details = vec![knot_core::l10n::t_with("update_window.up_to_date_detail",
                                                           &[("version", &running)])];
            content.details
                   .extend(requested.then(|| published(*pub_date)));
        }
        UpdateState::Failed(error) => {
            content.headline = knot_core::l10n::t("update_window.failed");
            content.details = vec![knot_core::l10n::t_with("update_window.failed_detail",
                                                           &[("reason", &error.to_string())])];
            content.choices = vec![Choice::OpenReleasePage, Choice::Close];
        }
        UpdateState::InstallFailed(reason) => {
            content.headline = knot_core::l10n::t("update_window.install_failed");
            content.details = vec![knot_core::l10n::t_with("update_window.install_failed_detail",
                                                           &[("version", &running),
                                                             ("reason", reason)])];
            content.choices = vec![Choice::OpenReleasePage, Choice::Close];
        }
        UpdateState::Preparing(checked) => {
            let version = checked.manifest.version.to_string();
            content.headline =
                knot_core::l10n::t_with("update_window.preparing", &[("version", &version)]);
            content.details = vec![knot_core::l10n::t("update_window.preparing_detail")];
        }
        UpdateState::Ready { checked, staged } => {
            let version = staged.version.to_string();
            content.headline =
                knot_core::l10n::t_with("update_window.ready", &[("version", &version)]);
            content.details = vec![knot_core::l10n::t("update_window.ready_detail")];
            content.notes_url = Some(checked.manifest.notes_url.clone());
            content.choices = vec![Choice::Restart, Choice::RemindLater];
        }
        UpdateState::Available(checked) => {
            let Decision::Available(offer) = &checked.decision
            else {
                // `record` only stores an available decision here.
                content.headline = knot_core::l10n::t("update_window.up_to_date");
                return content;
            };
            let version = offer.version.to_string();
            content.security = offer.is_security();
            content.headline = knot_core::l10n::t_with(if content.security {
                                                           "update_window.security_available"
                                                       }
                                                       else {
                                                           "update_window.available"
                                                       },
                                                       &[("version", &version)]);
            content.details =
                vec![knot_core::l10n::t_with("update_window.running", &[("version", &running)])];
            content.details
                   .extend(requested.then(|| published(checked.manifest.pub_date)));
            content.advisories = offer.security.iter().map(ToString::to_string).collect();
            content.notes_url = Some(checked.manifest.notes_url.clone());
            content.release_page.clone_from(&checked.manifest.notes_url);
            let main = match updates.install_method() {
                InstallMethod::InPlace => vec![Choice::Install],
                InstallMethod::Homebrew => {
                    content.brew_command = true;
                    vec![Choice::OpenReleasePage]
                }
                InstallMethod::ReleasePage => vec![Choice::Download],
            };
            content.choices = main;
            content.choices.push(Choice::RemindLater);
            if !content.security {
                content.choices.push(Choice::Skip);
            }
        }
    }
    content
}

/// "Published <date>.", shown for results the user asked for, since a feed
/// frozen on an old release still verifies (design, Risks).
fn published(date: OffsetDateTime) -> String {
    let date = date.format(format_description!("[year]-[month]-[day]"))
                   .unwrap_or_else(|_| date.to_string());
    knot_core::l10n::t_with("update_window.published", &[("date", &date)])
}

#[cfg(test)]
#[path = "content/tests.rs"]
mod tests;
