//! How the running copy was installed, which decides what the update window
//! offers (design D7, D8): install in place, point to `brew`, or open the
//! release page.

use std::path::{Path, PathBuf};

use crate::consts::{HOMEBREW_CASKROOM, HOMEBREW_DEFAULT_PREFIXES};

/// What the update window's main choice does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstallMethod {
    /// macOS, not from the cask: download, verify, replace the bundle.
    InPlace,
    /// The Homebrew cask owns the install: show `brew upgrade --cask knot-ai`.
    Homebrew,
    /// Linux and Windows, or a macOS copy not in an app bundle: open the
    /// release page.
    ReleasePage,
}

/// Where Homebrew and the cask would have put things. The real locations by
/// default; tests point it at a temporary folder.
pub(super) struct HomebrewProbe {
    pub(super) prefixes:     Vec<PathBuf>,
    /// The folders the cask installs `Knot.app` into.
    pub(super) applications: Vec<PathBuf>,
}

impl HomebrewProbe {
    /// `$HOMEBREW_PREFIX` if set, the default prefixes, and `/Applications`
    /// and `~/Applications`.
    pub(super) fn system() -> Self {
        let mut prefixes: Vec<PathBuf> = std::env::var_os("HOMEBREW_PREFIX").map(PathBuf::from)
                                                                            .into_iter()
                                                                            .collect();
        prefixes.extend(HOMEBREW_DEFAULT_PREFIXES.iter().map(PathBuf::from));
        let mut applications = vec![PathBuf::from("/Applications")];
        if let Some(home) = std::env::home_dir() {
            applications.push(home.join("Applications"));
        }
        Self { prefixes,
               applications }
    }

    /// Homebrew-installed: a `Caskroom/knot-ai` folder under a prefix, and the
    /// running bundle is `Knot.app` in one of the cask's application folders.
    /// The path alone shows nothing, since the cask copies into
    /// `/Applications`; the Caskroom alone doesn't either, since a copy run
    /// from elsewhere isn't the cask's.
    pub(super) fn installed_by_homebrew(&self, bundle: &Path) -> bool {
        let in_cask_location = self.applications
                                   .iter()
                                   .any(|folder| bundle == folder.join("Knot.app"));
        in_cask_location
        && self.prefixes
               .iter()
               .any(|prefix| prefix.join(HOMEBREW_CASKROOM).is_dir())
    }
}

/// The app bundle the running executable is in: the nearest ancestor named
/// `*.app`.
pub(super) fn running_bundle(executable: &Path) -> Option<PathBuf> {
    executable.ancestors()
              .find(|path| path.extension().is_some_and(|extension| extension == "app"))
              .map(Path::to_path_buf)
}

/// How this copy was installed. Reads the file system, so it runs once, at
/// startup, never on the render path.
pub(super) fn detect() -> InstallMethod {
    if !cfg!(target_os = "macos") {
        return InstallMethod::ReleasePage;
    }
    let Some(bundle) = std::env::current_exe().ok()
                                              .and_then(|exe| running_bundle(&exe))
    else {
        // `cargo run`: no bundle to replace.
        return InstallMethod::ReleasePage;
    };
    if HomebrewProbe::system().installed_by_homebrew(&bundle) {
        InstallMethod::Homebrew
    }
    else {
        InstallMethod::InPlace
    }
}

#[cfg(test)]
#[path = "install_method/tests.rs"]
mod tests;
