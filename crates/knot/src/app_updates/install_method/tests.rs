//! Homebrew detection (task 3.7) against a temporary prefix and
//! applications folder.

use std::path::Path;

use tempfile::TempDir;

use super::{HomebrewProbe, running_bundle};

struct Layout {
    _root:        TempDir,
    probe:        HomebrewProbe,
    applications: std::path::PathBuf,
}

fn layout(caskroom: bool) -> Layout {
    let root = TempDir::new().expect("a temporary root");
    let prefix = root.path().join("homebrew");
    let applications = root.path().join("Applications");
    std::fs::create_dir_all(&applications).expect("applications folder");
    if caskroom {
        std::fs::create_dir_all(prefix.join("Caskroom/knot-ai/1.47.0")).expect("caskroom");
    }
    Layout { probe: HomebrewProbe { prefixes:     vec![prefix],
                                    applications: vec![applications.clone()], },
             applications,
             _root: root }
}

#[test]
fn caskroom_and_the_cask_location_is_homebrew() {
    let layout = layout(true);

    assert!(layout.probe
                  .installed_by_homebrew(&layout.applications.join("Knot.app")));
}

#[test]
fn no_caskroom_is_a_direct_install() {
    let layout = layout(false);

    assert!(!layout.probe
                   .installed_by_homebrew(&layout.applications.join("Knot.app")));
}

#[test]
fn caskroom_but_a_bundle_elsewhere_is_a_direct_install() {
    let layout = layout(true);

    assert!(!layout.probe
                   .installed_by_homebrew(Path::new("/Users/someone/Downloads/Knot.app")));
}

#[test]
fn the_running_bundle_is_the_nearest_app_ancestor() {
    assert_eq!(running_bundle(Path::new("/Applications/Knot.app/Contents/MacOS/knot")).as_deref(),
               Some(Path::new("/Applications/Knot.app")));
    assert_eq!(running_bundle(Path::new("/Users/dev/Knot/target/debug/knot")),
               None);
}

#[test]
fn the_command_shown_is_the_fixed_cask_upgrade() {
    assert_eq!(crate::consts::BREW_UPGRADE_COMMAND,
               "brew upgrade --cask knot-ai");
}
