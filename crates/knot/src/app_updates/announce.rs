//! Whether a found update is announced (`app-updates`: "A found update is
//! announced once", "Security updates are flagged and can't be skipped").
//!
//! `announced_update_version` holds an announcement key: the version, with
//! `+security` appended when it was announced as a security update. A security
//! announcement covers a later ordinary one of the same version, but not
//! the other way round: a version first announced as ordinary is announced
//! again once a re-signed manifest lists an advisory for it.

use knot_update::Offer;

const SECURITY_SUFFIX: &str = "+security";

/// The key recorded once `offer` has been announced.
pub(super) fn key(offer: &Offer) -> String {
    if offer.is_security() {
        format!("{}{SECURITY_SUFFIX}", offer.version)
    }
    else {
        offer.version.to_string()
    }
}

/// Whether `announced` already covers `offer`.
pub(super) fn covered(announced: Option<&str>, offer: &Offer) -> bool {
    let Some(announced) = announced
    else {
        return false;
    };
    announced == key(offer)
    || (!offer.is_security()
        && announced.strip_suffix(SECURITY_SUFFIX) == Some(&offer.version.to_string()))
}

/// Whether a scheduled check notifies about an uncovered `offer`: not if
/// the user skipped its version, unless it is a security update.
pub(super) fn notifies(offer: &Offer, skipped: Option<&str>) -> bool {
    offer.is_security() || skipped != Some(&offer.version.to_string())
}
