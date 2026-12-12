//! The in-app updater's settings (`openspec/changes/in-app-updater`, D10)
//! persist with the preferences document, and a document written before
//! they existed reads as their defaults: checks on, nothing skipped or
//! announced.

use std::fs;

use tempfile::tempdir;

use crate::Settings;
use crate::consts::PREFERENCES_FILE;

#[test]
fn defaults_check_automatically_and_remember_nothing() {
    let settings = Settings::default();

    assert!(settings.auto_check_updates);
    assert_eq!(settings.skipped_update_version, None);
    assert_eq!(settings.announced_update_version, None);
}

#[test]
fn update_settings_survive_a_restart() {
    let dir = tempdir().expect("a temporary store root");
    let mut settings = Settings::with_store_root(dir.path());
    settings.auto_check_updates = false;
    settings.skipped_update_version = Some("1.47.0".to_owned());
    settings.announced_update_version = Some("1.47.1".to_owned());
    settings.persist_preferences().expect("preferences persist");

    let loaded = Settings::load_from_root(dir.path()).expect("the store loads");

    assert!(!loaded.auto_check_updates);
    assert_eq!(loaded.skipped_update_version.as_deref(), Some("1.47.0"));
    assert_eq!(loaded.announced_update_version.as_deref(), Some("1.47.1"));
}

#[test]
fn a_store_from_before_the_updater_reads_as_the_defaults() {
    let dir = tempdir().expect("a temporary store root");
    let mut settings = Settings::with_store_root(dir.path());
    settings.auto_check_updates = false;
    settings.skipped_update_version = Some("1.47.0".to_owned());
    settings.announced_update_version = Some("1.47.0".to_owned());
    settings.persist_preferences().expect("preferences persist");
    // Strip the keys, as a document written before the updater never had them.
    let path = dir.path().join(PREFERENCES_FILE);
    let mut document: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("the document reads"))
            .expect("the document is JSON");
    let object = document.as_object_mut().expect("an object");
    for key in ["autoCheckUpdates",
                "skippedUpdateVersion",
                "announcedUpdateVersion"]
    {
        assert!(object.remove(key).is_some(),
                "the setting is written under the key this test strips: {key}");
    }
    fs::write(&path, document.to_string()).expect("the document writes");

    let loaded = Settings::load_from_root(dir.path()).expect("the store loads");

    assert!(loaded.auto_check_updates);
    assert_eq!(loaded.skipped_update_version, None);
    assert_eq!(loaded.announced_update_version, None);
}
