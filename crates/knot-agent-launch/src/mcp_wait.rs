//! How long a launched agent waits on a Knot tool call while the user is
//! asked to confirm it.
//!
//! Only Claude's client can be given a limit for Knot's server alone. Codex
//! (5 minutes), opencode (10) and Gemini CLI (10) keep their own.

use std::path::Path;
use std::time::Duration;

use crate::consts::{CLAUDE_MCP_TOOL_TIMEOUT_ENV, CONFIRM_TOOL_TIMEOUT};
use crate::default_mode::{claude_config_dir, claude_settings_files};

/// The limit to give `agent_type`'s Knot server for a session in `cwd`, or
/// `None` for another type or when the user already chose one with
/// `MCP_TOOL_TIMEOUT`, which a per-server limit would override. Blocks: it
/// reads the settings files.
#[must_use]
pub fn claude_tool_timeout(agent_type: &str, cwd: &Path) -> Option<Duration> {
    timeout_with(agent_type,
                 cwd,
                 claude_config_dir().as_deref(),
                 std::env::var_os(CLAUDE_MCP_TOOL_TIMEOUT_ENV).is_some())
}

fn timeout_with(agent_type: &str, cwd: &Path, config_dir: Option<&Path>, in_env: bool)
                -> Option<Duration> {
    let users = || {
        in_env
        || claude_settings_files(cwd, config_dir).iter()
                                                 .any(|file| sets_timeout(file))
    };
    (agent_type == "claude" && !users()).then_some(CONFIRM_TOOL_TIMEOUT)
}

fn sets_timeout(file: &Path) -> bool {
    std::fs::read_to_string(file).ok()
                                 .and_then(|text| {
                                     serde_json::from_str::<serde_json::Value>(&text).ok()
                                 })
                                 .is_some_and(|settings| {
                                     !settings["env"][CLAUDE_MCP_TOOL_TIMEOUT_ENV].is_null()
                                 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_claude_without_its_own_limit_is_given_one() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let cwd = dir.path();
        assert_eq!(timeout_with("claude", cwd, None, false),
                   Some(CONFIRM_TOOL_TIMEOUT));
        assert_eq!(timeout_with("codex", cwd, None, false), None);
        assert_eq!(timeout_with("claude", cwd, None, true), None);

        std::fs::write(cwd.join("settings.json"),
                       r#"{ "env": { "MCP_TOOL_TIMEOUT": "90000" } }"#).expect("settings");
        assert_eq!(timeout_with("claude", cwd, Some(cwd), false), None);
    }
}
