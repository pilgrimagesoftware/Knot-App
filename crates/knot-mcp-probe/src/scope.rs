//! Which of an agent CLI's configuration files defines a server (#549).
//!
//! Claude Code keeps servers in three places - the local scope (this project,
//! this user, in `~/.claude.json`), the project scope (`.mcp.json`, shared
//! with the repository) and the user scope (every project, in
//! `~/.claude.json`) - and `claude mcp remove` takes the one to remove from.
//! A row records the scopes its name was found in, so a removal names exactly
//! those rather than guessing.
//!
//! Like [`crate::launch`], this reads configuration only to describe a row
//! the CLI already listed. It never decides what servers exist.

use std::fmt;

/// One of the configuration files a server can be defined in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConfigScope {
    /// This project only, private to the user.
    Local,
    /// This project, shared with the repository.
    Project,
    /// Every project of this user.
    User,
}

impl ConfigScope {
    /// The value `claude mcp remove --scope` takes.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Project => "project",
            Self::User => "user",
        }
    }
}

impl fmt::Display for ConfigScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::ConfigScope;

    #[test]
    fn each_scope_is_the_word_the_cli_takes() {
        assert_eq!(ConfigScope::Local.to_string(), "local");
        assert_eq!(ConfigScope::Project.to_string(), "project");
        assert_eq!(ConfigScope::User.to_string(), "user");
    }
}
