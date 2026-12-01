//! Which configuration keys name a program for git to run.
//!
//! Only keys git consults during the commands Knot runs (status, diff,
//! numstat, ls-files, add/reset/restore, commit, branch, rev-parse, remote,
//! worktree add) are listed. Keys that only commands Knot never runs read -
//! `alias.*`, `difftool.*.cmd`, `mergetool.*.cmd`, `browser.*.cmd`,
//! `man.*.cmd`, `guitool.*.cmd`, `web.browser`, `submodule.*.update`,
//! `sendemail.*` - are left out: they cannot run through Knot.
//!
//! Also left out are the programs Knot already turns off on every call it
//! makes on its own (`consts::CALL_CONFIG`, `NO_HOOKS_CONFIG`, and the
//! diff options): `core.fsmonitor`, `core.hooksPath`, `diff.external` and
//! `diff.*.textconv`. Asking about them would ask about something that does
//! not run - a repository whose only such setting is a hooks folder (husky,
//! say) would prompt for nothing. The user's own commit, which keeps the
//! repository's hooks, runs them as a terminal would.

use std::fmt;

use crate::visible::visible;

/// One repository configuration entry that names a program, as git reports
/// it: section and key lower-cased, a subsection as written.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramSetting {
    /// The submodule whose configuration holds the entry, as its path from
    /// the repository's top (`vendor/lib`, `a/b` for one nested in `a`), or
    /// `None` for the repository's own.
    pub submodule: Option<String>,
    pub key:       String,
    pub value:     String,
}

impl ProgramSetting {
    /// The value with every control character written as `\xNN`, so what a
    /// person is shown is exactly what is configured - a carriage return or
    /// a line-erase in a value cannot hide the text before it.
    pub fn visible_value(&self) -> String {
        visible(&self.value)
    }

    /// The entry as saved with a trust decision: as configured, unescaped,
    /// with its submodule's path in front when it has one.
    pub fn fingerprint(&self) -> String {
        match &self.submodule {
            Some(submodule) => format!("[{submodule}] {}={}", self.key, self.value),
            None => format!("{}={}", self.key, self.value),
        }
    }
}

impl fmt::Display for ProgramSetting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(submodule) = &self.submodule {
            write!(f, "[{}] ", visible(submodule))?;
        }
        write!(f, "{}={}", visible(&self.key), self.visible_value())
    }
}

/// Whether `key` (as `git config --list` prints it) set to `value` makes git
/// run a program, or read another file that could.
pub(crate) fn names_a_program(key: &str, value: &str) -> bool {
    let key = key.to_ascii_lowercase();
    let Some((section, rest)) = key.split_once('.')
    else {
        return false;
    };
    // A subsection may itself hold dots (`credential.https://host.helper`),
    // so the name is whatever follows the last one.
    let (subsection, name) = match rest.rsplit_once('.') {
        Some((subsection, name)) => (Some(subsection), name),
        None => (None, rest),
    };
    match (section, subsection, name) {
        ("pager", None, _) => !is_boolean(value),
        ("core",
         None,
         "sshcommand" | "editor" | "pager" | "askpass" | "gitproxy" | "alternaterefscommand")
        | ("filter", Some(_), "clean" | "smudge" | "process")
        | ("diff", Some(_), "command")
        | ("merge", Some(_), "driver")
        | ("credential", _, "helper")
        | ("gpg", _, "program")
        | ("gpg", Some("ssh"), "defaultkeycommand")
        | ("hook", Some(_), "command")
        | ("sequence", None, "editor")
        | ("remote", Some(_), "uploadpack" | "receivepack" | "vcs")
        | ("trailer", Some(_), "cmd" | "command")
        | ("include", None, "path")
        | ("includeif", Some(_), "path") => true,
        // `ext::` runs a command as a transport; it is off unless allowed.
        ("protocol", None, "allow") => value.eq_ignore_ascii_case("always"),
        ("protocol", Some("ext"), "allow") => !value.eq_ignore_ascii_case("never"),
        _ => false,
    }
}

/// git's boolean spellings: `pager.<cmd>` set to one turns the pager on or
/// off rather than naming a program.
fn is_boolean(value: &str) -> bool {
    ["true", "false", "yes", "no", "on", "off", "1", "0", ""].iter()
                                                             .any(|word| {
                                                                 value.eq_ignore_ascii_case(word)
                                                             })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_that_run_programs_are_recognised() {
        for (key, value) in [("filter.lfs.clean", "git-lfs clean -- %f"),
                             ("filter.x.smudge", "cat"),
                             ("filter.x.process", "x"),
                             ("diff.x.command", "x"),
                             ("merge.x.driver", "x"),
                             ("core.sshCommand", "ssh"),
                             ("core.editor", "vi"),
                             ("core.pager", "less"),
                             ("core.askPass", "x"),
                             ("credential.helper", "store"),
                             ("credential.https://example.com.helper", "x"),
                             ("gpg.program", "gpg"),
                             ("gpg.ssh.program", "x"),
                             ("gpg.ssh.defaultKeyCommand", "x"),
                             ("hook.lint.command", "x"),
                             ("sequence.editor", "x"),
                             ("pager.log", "less"),
                             ("remote.origin.uploadpack", "x"),
                             ("remote.origin.vcs", "x"),
                             ("trailer.sign.command", "x"),
                             ("include.path", "../x.cfg"),
                             ("includeIf.gitdir:~/src/.path", "x.cfg"),
                             ("protocol.ext.allow", "always"),
                             ("protocol.allow", "always")]
        {
            assert!(names_a_program(key, value), "{key}={value}");
        }
    }

    #[test]
    fn keys_that_run_nothing_through_knot_are_not() {
        for (key, value) in [("core.fsmonitor", "true"),
                             // Turned off on every call Knot makes on its own.
                             ("core.fsmonitor", "/tmp/monitor"),
                             ("core.hooksPath", ".husky"),
                             ("diff.external", "x"),
                             ("diff.x.textconv", "cat"),
                             ("core.fsmonitor", "false"),
                             ("pager.log", "false"),
                             ("core.bare", "false"),
                             ("diff.x.binary", "true"),
                             ("merge.x.name", "x"),
                             ("user.email", "a@example.com"),
                             ("remote.origin.url", "x"),
                             ("alias.co", "!rm -rf"),
                             ("protocol.ext.allow", "never"),
                             ("protocol.allow", "user"),
                             ("notakey", "x")]
        {
            assert!(!names_a_program(key, value), "{key}={value}");
        }
    }

    #[test]
    fn a_value_with_control_characters_is_shown_escaped() {
        let setting = ProgramSetting { submodule: None,
                                       key:       "filter.x.clean".to_owned(),
                                       value:     "safe\u{15}\rrm -rf ~".to_owned(), };

        assert_eq!(setting.to_string(),
                   "filter.x.clean=safe\\u{15}\\u{d}rm -rf ~");
    }

    /// The trust banner shows the entry through `Display`: a value that
    /// reorders or hides part of itself is written out, as in the MCP
    /// confirmation dialog, and saved as configured.
    #[test]
    fn bidi_and_zero_width_characters_are_written_out() {
        let setting = ProgramSetting { submodule: Some("lib\u{200b}".to_owned()),
                                       key:       "core.pager".to_owned(),
                                       value:     "less\u{202e}hs.txt\u{200d}".to_owned(), };

        let shown = setting.to_string();

        assert_eq!(shown,
                   "[lib\\u{200b}] core.pager=less\\u{202e}hs.txt\\u{200d}");
        assert!(!shown.contains(['\u{202e}', '\u{200b}', '\u{200d}']));
        assert_eq!(setting.fingerprint(),
                   "[lib\u{200b}] core.pager=less\u{202e}hs.txt\u{200d}");
    }

    #[test]
    fn a_submodules_entry_is_shown_and_saved_with_its_path() {
        let setting = ProgramSetting { submodule: Some("vendor/lib".to_owned()),
                                       key:       "filter.x.clean".to_owned(),
                                       value:     "cat".to_owned(), };

        assert_eq!(setting.to_string(), "[vendor/lib] filter.x.clean=cat");
        assert_eq!(setting.fingerprint(), "[vendor/lib] filter.x.clean=cat");
    }
}
