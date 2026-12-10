//! The environment an ACP adapter is installed into and spawned from: Knot's
//! own npm prefix, and the search path that finds what is installed there.
//!
//! One value carries both, so the install, the spawn and the update check
//! cannot disagree about where an adapter lives - an install that lands
//! somewhere the spawn does not look is exactly a failed install, only
//! later.

use std::path::{Path, PathBuf};

/// Where Knot installs npm adapters, and the `PATH` it spawns adapters and
/// their package manager with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterEnv {
    prefix:      Option<PathBuf>,
    search_path: String,
}

impl AdapterEnv {
    /// This process's environment: [`knot_core::adapter_prefix`] over
    /// [`knot_core::exec_path::search_path`].
    #[must_use]
    pub fn platform() -> Self {
        Self::new(knot_core::adapter_prefix(),
                  &knot_core::exec_path::search_path())
    }

    /// `prefix`'s `bin` directory ahead of `base_search_path`.
    ///
    /// First, not last: the prefix holds only what Knot installed, so the
    /// one case where it shadows anything is an adapter that is also
    /// installed elsewhere - and then Knot's copy is the one its update
    /// button keeps current. An adapter installed only elsewhere (an older
    /// `npm install -g`, a Homebrew package) is still found further along.
    ///
    /// With no prefix (no home directory to put one in), the base search
    /// path alone - adapters already installed still launch; an install
    /// fails with a reason.
    #[must_use]
    pub fn new(prefix: Option<PathBuf>, base_search_path: &str) -> Self {
        let search_path = match &prefix {
            Some(prefix) => {
                let bin = prefix.join("bin");
                let bin = bin.to_string_lossy();
                let rest = base_search_path.split(':')
                                           .filter(|entry| !entry.is_empty() && *entry != bin);
                std::iter::once(bin.as_ref()).chain(rest)
                                             .collect::<Vec<_>>()
                                             .join(":")
            }
            None => base_search_path.to_owned(),
        };
        Self { prefix,
               search_path }
    }

    /// The npm prefix to install into, or `None` when there is none.
    #[must_use]
    pub fn prefix(&self) -> Option<&Path> {
        self.prefix.as_deref()
    }

    /// The `PATH` to spawn an adapter, or its package manager, with.
    #[must_use]
    pub fn search_path(&self) -> &str {
        &self.search_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `<prefix>/bin` as this platform spells it - `PathBuf::join` uses `\`
    /// on Windows, which CI also tests.
    fn bin(prefix: &str) -> String {
        Path::new(prefix).join("bin").display().to_string()
    }

    #[test]
    fn the_prefix_bin_directory_is_searched_first() {
        let env = AdapterEnv::new(Some(PathBuf::from("/data/knot/adapters")), "/usr/bin:/bin");
        assert_eq!(env.search_path(),
                   format!("{}:/usr/bin:/bin", bin("/data/knot/adapters")));
    }

    /// An adapter already installed globally keeps resolving: the base path
    /// is all still there, after the prefix.
    #[test]
    fn the_base_search_path_is_kept_after_the_prefix() {
        let base = "/usr/bin:/usr/local/bin:/home/u/.npm-global/bin";
        let env = AdapterEnv::new(Some(PathBuf::from("/p")), base);
        assert_eq!(env.search_path(), format!("{}:{base}", bin("/p")));
    }

    #[test]
    fn the_prefix_bin_directory_is_not_named_twice() {
        let base = format!("/usr/bin:{}::/bin", bin("/p"));
        let env = AdapterEnv::new(Some(PathBuf::from("/p")), &base);
        assert_eq!(env.search_path(), format!("{}:/usr/bin:/bin", bin("/p")));
    }

    #[test]
    fn without_a_prefix_the_base_search_path_is_used_unchanged() {
        let env = AdapterEnv::new(None, "/usr/bin:/bin");
        assert_eq!(env.prefix(), None);
        assert_eq!(env.search_path(), "/usr/bin:/bin");
    }
}
