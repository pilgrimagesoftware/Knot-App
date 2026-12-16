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

    /// `prefix`'s [`bin_dir`] ahead of `base_search_path`.
    ///
    /// First, not last: the prefix holds only what Knot installed, so the
    /// one case where it shadows anything is an adapter that is also
    /// installed elsewhere - and then Knot's copy is the one its update
    /// button keeps current. An adapter installed only elsewhere (an older
    /// `npm install -g`, a Homebrew package) is still found further along.
    ///
    /// Split and joined with this platform's separator (`;` on Windows,
    /// where `C:\...` entries contain `:`), per #585.
    ///
    /// With no prefix (no home directory to put one in), the base search
    /// path alone - adapters already installed still launch; an install
    /// fails with a reason. The same when the prefix's directory cannot be
    /// named on a search path (see `prefixed`).
    #[must_use]
    pub fn new(prefix: Option<PathBuf>, base_search_path: &str) -> Self {
        let search_path = prefix.as_deref()
                                .and_then(|prefix| prefixed(&bin_dir(prefix), base_search_path))
                                .unwrap_or_else(|| base_search_path.to_owned());
        Self { prefix,
               search_path }
    }

    /// The npm prefix to install into, or `None` when there is none.
    #[must_use]
    pub fn prefix(&self) -> Option<&Path> {
        self.prefix.as_deref()
    }

    /// Where an install into [`Self::prefix`] puts the adapter's
    /// executables, or `None` when there is no prefix.
    #[must_use]
    pub fn bin_dir(&self) -> Option<PathBuf> {
        self.prefix.as_deref().map(bin_dir)
    }

    /// The `PATH` to spawn an adapter, or its package manager, with.
    #[must_use]
    pub fn search_path(&self) -> &str {
        &self.search_path
    }
}

/// Where `npm install -g --prefix <prefix>` puts executables: `<prefix>/bin`
/// on Unix, and `<prefix>` itself on Windows, where npm writes its `.cmd`
/// shims beside `node_modules` (#585).
fn bin_dir(prefix: &Path) -> PathBuf {
    if cfg!(windows) {
        prefix.to_path_buf()
    }
    else {
        prefix.join("bin")
    }
}

/// `bin` ahead of `base`'s entries, empty ones and `bin` itself dropped.
/// `None` when `join_paths` refuses `bin`: on Unix one holding `:`, on
/// Windows one holding `"` (std quotes an entry holding `;` instead, so that
/// one is kept). Every other entry came out of `split_paths`, which never
/// yields either.
fn prefixed(bin: &Path, base: &str) -> Option<String> {
    let rest =
        std::env::split_paths(base).filter(|entry| !entry.as_os_str().is_empty() && entry != bin);
    std::env::join_paths(std::iter::once(bin.to_path_buf()).chain(rest)).ok()
                                                                        .map(|joined| {
                                                                            joined.to_string_lossy()
                                                                                  .into_owned()
                                                                        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `entries` joined with this platform's separator - `;` on Windows,
    /// which CI also tests.
    fn joined(entries: &[&str]) -> String {
        std::env::join_paths(entries).expect("no separator in a test entry")
                                     .to_string_lossy()
                                     .into_owned()
    }

    /// `<prefix>`'s executables directory as this platform lays it out.
    fn bin(prefix: &str) -> String {
        bin_dir(Path::new(prefix)).display().to_string()
    }

    #[test]
    fn the_prefix_bin_directory_is_searched_first() {
        let env = AdapterEnv::new(Some(PathBuf::from("/data/knot/adapters")),
                                  &joined(&["/usr/bin", "/bin"]));
        assert_eq!(env.search_path(),
                   joined(&[&bin("/data/knot/adapters"), "/usr/bin", "/bin"]));
    }

    /// An adapter already installed globally keeps resolving: the base path
    /// is all still there, after the prefix.
    #[test]
    fn the_base_search_path_is_kept_after_the_prefix() {
        let base = ["/usr/bin", "/usr/local/bin", "/home/u/.npm-global/bin"];
        let env = AdapterEnv::new(Some(PathBuf::from("/p")), &joined(&base));
        assert_eq!(env.search_path(),
                   joined(&[&[bin("/p").as_str()], &base[..]].concat()));
    }

    #[test]
    fn the_prefix_bin_directory_is_not_named_twice() {
        let base = joined(&["/usr/bin", &bin("/p"), "", "/bin"]);
        let env = AdapterEnv::new(Some(PathBuf::from("/p")), &base);
        assert_eq!(env.search_path(), joined(&[&bin("/p"), "/usr/bin", "/bin"]));
    }

    #[test]
    fn without_a_prefix_the_base_search_path_is_used_unchanged() {
        let base = joined(&["/usr/bin", "/bin"]);
        let env = AdapterEnv::new(None, &base);
        assert_eq!(env.prefix(), None);
        assert_eq!(env.bin_dir(), None);
        assert_eq!(env.search_path(), base);
    }

    /// #585: Windows entries hold a drive letter's `:`, so splitting on a
    /// literal `:` would cut `C:\Program Files\nodejs` in two.
    #[cfg(windows)]
    #[test]
    fn windows_entries_with_drive_letters_survive_intact() {
        let base = r"C:\Program Files\nodejs;C:\Windows\System32";
        let env = AdapterEnv::new(Some(PathBuf::from(r"C:\Users\u\AppData\Local\Knot\adapters")),
                                  base);
        assert_eq!(env.search_path(),
                   format!(r"C:\Users\u\AppData\Local\Knot\adapters;{base}"));
    }

    /// #585: npm's Windows global layout has no `bin` directory; the shims
    /// sit in the prefix itself.
    #[test]
    fn the_bin_directory_follows_npms_platform_layout() {
        let env = AdapterEnv::new(Some(PathBuf::from("/p")), "");
        let expected = if cfg!(windows) {
            PathBuf::from("/p")
        }
        else {
            PathBuf::from("/p/bin")
        };
        assert_eq!(env.bin_dir(), Some(expected));
    }

    /// A prefix that cannot be put on a search path is left off it rather
    /// than mangling the entries after it: on Unix one holding `:`, on
    /// Windows one holding `"`.
    #[test]
    fn a_prefix_join_paths_refuses_is_left_off_the_search_path() {
        let refused = if cfg!(windows) { "\"" } else { ":" };
        let base = joined(&["/usr/bin", "/bin"]);
        let env = AdapterEnv::new(Some(PathBuf::from(format!("/odd{refused}dir"))), &base);
        assert_eq!(env.search_path(), base);
    }

    /// Windows' separator is not refused: std quotes the entry, and
    /// `split_paths` reads it back whole.
    #[cfg(windows)]
    #[test]
    fn a_windows_prefix_holding_a_semicolon_is_quoted_and_kept() {
        let env = AdapterEnv::new(Some(PathBuf::from("/odd;dir")),
                                  &joined(&["/usr/bin", "/bin"]));
        assert_eq!(env.search_path(), "\"/odd;dir\";/usr/bin;/bin");
        assert_eq!(std::env::split_paths(env.search_path()).next(),
                   Some(PathBuf::from("/odd;dir")));
    }
}
