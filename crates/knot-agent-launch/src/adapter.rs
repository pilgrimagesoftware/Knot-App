//! Per-agent-type ACP adapter registry: for each agent type, whether it has
//! a known way to speak ACP (command template + capability flags) or falls
//! back to the terminal launch path unchanged.
//!
//! Contract: `openspec/specs/agent-launch-command/spec.md`'s "ACP launch
//! path" requirement, design decision 2.

use std::ffi::OsString;
use std::path::Path;

/// How to install an adapter's binary on the user's behalf when it isn't
/// found - see design.md decision 6. Only declared for adapters published as
/// an npm package.
///
/// The install goes into Knot's own prefix
/// ([`knot_core::adapter_prefix`]), never npm's global one, which a
/// distribution's packaged Node.js owns as root (#558). The arguments are
/// therefore built from [`Self::package`] and that prefix by
/// [`Self::install_args`] rather than declared, so the package a version
/// check asks about is the one an install installs, by construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallMethod {
    /// The package manager to run. Always `npm` today: the arguments
    /// [`Self::install_args`] builds are npm's.
    pub command: &'static str,
    /// The npm package that provides the adapter's binary.
    pub package: &'static str,
}

impl InstallMethod {
    /// `npm install -g --prefix <prefix> <package>`.
    ///
    /// `-g` with `--prefix` is a global-style install rooted at `prefix`:
    /// the package goes to `<prefix>/lib/node_modules` and its executables
    /// are linked into `<prefix>/bin`, which [`crate::AdapterEnv`] puts on
    /// the adapter's search path. A plain `--prefix` install would be a
    /// project-local one, with its executables under `node_modules/.bin`.
    #[must_use]
    pub fn install_args(&self, prefix: &Path) -> Vec<OsString> {
        vec!["install".into(),
             "-g".into(),
             "--prefix".into(),
             prefix.as_os_str().to_owned(),
             self.package.into()]
    }
}

/// How to launch `agent_type`'s ACP adapter subprocess, and what it
/// supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdapterConfig {
    /// The adapter binary/command to spawn (e.g. a `*-acp` wrapper, or the
    /// agent's own CLI if it speaks ACP natively).
    pub command:                   &'static str,
    /// Extra fixed arguments the adapter command needs before Knot's own
    /// per-session args (cwd, MCP config).
    pub args:                      &'static [&'static str],
    /// Whether Knot should try to resume this type's prior session.
    ///
    /// A claim about the adapter family, reported to other agents as the
    /// `resume` tag. It is not what decides a resume: a connected adapter
    /// is asked for `session/load` only if its `initialize` advertises
    /// `loadSession`, so a version that predates loading stays fresh.
    pub supports_resume:           bool,
    pub supports_permission_modes: bool,
    /// How to install `command` if it isn't found, or `None` if this
    /// adapter type has no declared package-manager install path.
    pub install:                   Option<InstallMethod>,
}

/// Looks up `agent_type`'s ACP adapter, if any is confirmed working.
///
/// Populated from the research spike's findings
/// (`openspec/changes/acp-agent-panel-ui/acp-adapter-findings.md`, task
/// 1.1). `claude` and `gemini` have each been exercised against a live
/// handshake (task 1.2); the rest are per-vendor-doc claims, not yet run.
/// Agent types with no known ACP path (or not otherwise
/// supported by Knot - Cursor, QwenCode) return `None` and launch through
/// the existing terminal path per the "Panel-mode agent with no adapter"
/// fallback requirement. A wrong or premature entry here costs one config
/// fix, not a design change, per the change's rollout plan.
pub fn acp_adapter(agent_type: &str) -> Option<AdapterConfig> {
    match agent_type {
        // Adapter package `@agentclientprotocol/claude-agent-acp` (npm),
        // exposing the `claude-agent-acp` binary once installed - and
        // auto-installed on first use if it isn't (design.md decision 6).
        "claude" => Some(AdapterConfig { command:                   "claude-agent-acp",
                                         args:                      &[],
                                         supports_resume:           true,
                                         supports_permission_modes: true,
                                         install:                   Some(InstallMethod { command: "npm",
                                                                                         package: "@agentclientprotocol/claude-agent-acp", }), }),
        // The npm adapter includes a compatible Codex CLI dependency and
        // installs the `codex-acp` executable alongside Claude's adapter.
        // `codex-acp` 2.0.0 implements `session/load` and advertises
        // `loadSession` (#540); an older one that does not is never asked,
        // since the resume is gated on what the adapter advertises.
        "codex" => Some(AdapterConfig { command:                   "codex-acp",
                                        args:                      &[],
                                        supports_resume:           true,
                                        supports_permission_modes: true,
                                        install:                   Some(InstallMethod { command: "npm",
                                                                                        package: "@agentclientprotocol/codex-acp", }), }),
        // Native ACP subcommand - no install step (the opencode CLI
        // itself is the agent).
        "opencode" => Some(AdapterConfig { command:                   "opencode",
                                           args:                      &["acp"],
                                           supports_resume:           true,
                                           supports_permission_modes: true,
                                           install:                   None, }),
        // Native ACP flag - no install step.
        // `--skip-trust` is required for headless/automated invocation -
        // confirmed live (task 1.2): without it gemini blocks on an
        // interactive "trust this workspace?" prompt that never resolves
        // when driven over stdio instead of a real terminal.
        "gemini" => Some(AdapterConfig { command:                   "gemini",
                                         args:                      &["--acp", "--skip-trust"],
                                         supports_resume:           true,
                                         supports_permission_modes: true,
                                         install:                   None, }),
        // Native ACP flag (stdio transport, the ACP default) - no install
        // step.
        "copilot" => Some(AdapterConfig { command:                   "copilot",
                                          args:                      &["--acp"],
                                          supports_resume:           true,
                                          supports_permission_modes: true,
                                          install:                   None, }),
        // Native ACP subcommand (`agy acp`, protocol v1 over stdio) - no
        // install step. Needs a prior sign-in (`agy acp --login`).
        //
        // `--process-per-session` is what gets Knot's MCP server into the
        // session (#431). Since agy 1.5.9, plain `agy acp` shares one backend
        // across sessions and stops advertising `mcpCapabilities.http`, so
        // Knot sends an empty `mcpServers` and the agent has no Knot tools.
        // In this mode agy serves each session from its own worker, booted
        // with that session's MCP servers, and advertises `http` again
        // (checked live against agy 1.5.9). The worker exits with its
        // front, so `kill_on_drop` still takes the whole session down.
        "antigravity" => Some(AdapterConfig { command:                   "agy",
                                              args:                      &["acp",
                                                                           "--process-per-session"],
                                              supports_resume:           true,
                                              supports_permission_modes: true,
                                              install:                   None, }),
        _ => None,
    }
}

/// The `PATH` adapter subprocesses and their install commands are spawned
/// with: Knot's own adapter prefix first, then
/// [`knot_core::exec_path::search_path`] - the process's own `PATH` followed
/// by the standard install locations. A Finder-launched GUI process gains the
/// locations launchd's `/usr/bin:/bin:/usr/sbin:/sbin` omits, so a registered
/// adapter installed in one of them launches instead of failing with "No
/// such file or directory".
///
/// [`crate::AdapterEnv::platform`]'s search path; callers that also install
/// should hold the [`crate::AdapterEnv`] itself, so both read one value.
#[must_use]
pub fn adapter_path() -> String {
    crate::AdapterEnv::platform().search_path().to_owned()
}

/// The search path [`adapter_path`] builds on, without the adapter prefix,
/// for tests and callers already holding the values.
#[must_use]
pub fn adapter_path_for(process_path: &str, home: &str) -> String {
    knot_core::exec_path::search_path_for(process_path, home)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmed_agent_types_have_registered_adapters() {
        for (agent_type, command) in [("claude", "claude-agent-acp"),
                                      ("codex", "codex-acp"),
                                      ("opencode", "opencode"),
                                      ("gemini", "gemini"),
                                      ("copilot", "copilot"),
                                      ("antigravity", "agy")]
        {
            let adapter = acp_adapter(agent_type);
            assert_eq!(adapter.map(|a| a.command),
                       Some(command),
                       "{agent_type} should have a registered adapter");
        }
    }

    /// The roster is the list of types Knot knows; this table is which of
    /// them speak ACP. A type added there without a decision here would
    /// silently launch through the terminal path, which is a real answer
    /// for `shell` and a bug for a coding agent - so every row has to be
    /// named in one of these two tests.
    #[test]
    fn every_known_agent_type_is_decided_about() {
        let decided = ["claude",
                       "codex",
                       "opencode",
                       "gemini",
                       "copilot",
                       "antigravity",
                       "shell",
                       "custom1",
                       "custom2"];
        for kind in knot_core::agent_type::ALL {
            assert!(decided.contains(&kind.id),
                    "{} is in the roster but no adapter test names it",
                    kind.id);
        }
    }

    #[test]
    fn unsupported_or_unknown_agent_types_have_no_adapter() {
        for agent_type in ["shell",
                           "custom1",
                           "custom2",
                           "unknown-type",
                           "cursor",
                           "qwencode"]
        {
            assert_eq!(acp_adapter(agent_type),
                       None,
                       "{agent_type} should have no registered adapter");
        }
    }

    /// Without `--process-per-session`, agy 1.5.9 advertises no MCP
    /// transport and Knot's server never reaches the session (#431).
    #[test]
    fn antigravity_runs_a_worker_per_session_so_it_takes_mcp_servers() {
        assert_eq!(acp_adapter("antigravity").unwrap().args,
                   &["acp", "--process-per-session"]);
    }

    /// `codex-acp` 2.0.0 loads sessions (#540). Whether a given install
    /// does is its advertised `loadSession`, checked at connect; this is
    /// only what Knot tries and reports.
    #[test]
    fn codex_resume_is_supported() {
        assert!(acp_adapter("codex").unwrap().supports_resume);
    }

    /// Every registered adapter is now resume-capable, so the `resume` tag
    /// no longer tells types apart - but a new adapter added without it
    /// should be a decision, not an accident.
    #[test]
    fn every_registered_adapter_supports_resume() {
        for agent_type in ["claude",
                           "codex",
                           "opencode",
                           "gemini",
                           "copilot",
                           "antigravity"]
        {
            assert!(acp_adapter(agent_type).unwrap().supports_resume,
                    "{agent_type} should try to resume");
        }
    }

    #[test]
    fn claude_and_codex_adapters_can_be_installed() {
        for agent_type in ["claude", "codex"] {
            assert_eq!(acp_adapter(agent_type).unwrap()
                                              .install
                                              .map(|install| install.command),
                       Some("npm"),
                       "{agent_type} should declare its npm installer");
        }
    }

    /// The Linux failure in #558: the install must name Knot's own prefix
    /// and keep `-g`, or the binary lands somewhere the search path does not
    /// look.
    #[test]
    fn install_targets_the_given_prefix_as_a_global_style_install() {
        let install = acp_adapter("claude").unwrap().install.unwrap();
        let args = install.install_args(Path::new("/home/u/.local/share/knot/adapters"));
        assert_eq!(args,
                   ["install",
                    "-g",
                    "--prefix",
                    "/home/u/.local/share/knot/adapters",
                    "@agentclientprotocol/claude-agent-acp"]);
    }

    /// The merging itself is `knot_core::exec_path`'s, and tested there.
    /// This is the capability's own guarantee: the path an adapter is
    /// spawned under names the standard install locations even when the app
    /// was launched from Finder.
    #[test]
    fn adapter_path_covers_the_launchd_gui_path() {
        let path = adapter_path_for("/usr/bin:/bin:/usr/sbin:/sbin", "/Users/tester");
        for expected in ["/opt/homebrew/bin",
                         "/usr/local/bin",
                         "/Users/tester/.cargo/bin",
                         "/Users/tester/.local/bin",
                         "/Users/tester/.npm-global/bin"]
        {
            assert!(path.split(':').any(|e| e == expected),
                    "missing {expected} in {path}");
        }
        assert_eq!(path.split(':').next(),
                   Some("/usr/bin"),
                   "the launchd entries must still come first when present");
    }
}
