//! Installing a missing ACP adapter into Knot's own npm prefix (#558).
//!
//! Per design.md decision 6 the install runs silently, with no confirmation
//! prompt - the adapter is Knot-published configuration, not arbitrary
//! user-supplied code. It never runs with elevated privileges: npm's global
//! prefix may belong to root, so the install goes into a prefix the user
//! owns instead of asking for one they don't.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::Output;
use std::time::Duration;

use knot_acp::{AcpError, Result as AcpResult};
use knot_agent_launch::{AdapterEnv, InstallMethod};
use knot_core::exec_path::resolve_program_on;
use tokio::process::Command;

use crate::consts::{NPM_INSTALL_TIMEOUT, NPM_STDERR_LINES};

/// Runs `install` into `env`'s prefix, to completion.
pub(super) async fn run_install(install: InstallMethod, env: &AdapterEnv) -> AcpResult<()> {
    let prefix = env.prefix().ok_or_else(|| {
                                  AcpError::InstallFailed("no home directory to install the \
                                                          adapter into"
                                                                       .to_owned())
                              })?;
    let args = install.install_args(prefix);
    let shown: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
    let shown = format!("{} {}", install.command, shown.join(" "));
    let npm = NpmCall { install,
                        env,
                        shown: &shown,
                        timeout: NPM_INSTALL_TIMEOUT,
                        fail: AcpError::InstallFailed };
    let output = npm.run(&args).await?;
    if !output.status.success() {
        return Err(npm.exited(&output));
    }
    Ok(())
}

/// One npm invocation for an adapter: what runs, how it is named in errors,
/// how long it may take, and which [`AcpError`] its failures become.
///
/// The one place an adapter's npm is spawned (#597), so every call gets
/// the search path, the timeout and the stderr cut the same way.
pub(super) struct NpmCall<'a> {
    pub(super) install: InstallMethod,
    pub(super) env:     &'a AdapterEnv,
    /// The command line as the user would type it, for error messages.
    pub(super) shown:   &'a str,
    pub(super) timeout: Duration,
    /// `AcpError::InstallFailed` or `AcpError::UpdateCheckFailed`.
    pub(super) fail:    fn(String) -> AcpError,
}

impl NpmCall<'_> {
    /// Runs npm with `args` to completion, or kills it once `self.timeout`
    /// passes. Only failing to start or to finish is an error here: a
    /// non-zero exit is returned for the caller to judge, because
    /// `npm list` exits non-zero when the package is absent.
    pub(super) async fn run<I, S>(&self, args: I) -> AcpResult<Output>
        where I: IntoIterator<Item = S>,
              S: AsRef<OsStr> {
        let shown = self.shown;
        let program = installer(self.install, self.env)?;
        let output = Command::new(program).args(args)
                                          // npm runs under `node`, which may itself live only in
                                          // a directory the GUI's PATH misses.
                                          .env("PATH", self.env.search_path())
                                          // A timed-out `output()` future is dropped, and
                                          // with it the child: this makes the drop kill it
                                          // instead of leaving npm running unwatched.
                                          .kill_on_drop(true)
                                          .output();
        match tokio::time::timeout(self.timeout, output).await {
            Ok(Ok(output)) => Ok(output),
            Ok(Err(error)) => Err((self.fail)(format!("failed to run `{shown}`: {error}"))),
            Err(_elapsed) => Err((self.fail)(format!("`{shown}` did not finish within {}s and \
                                                       was stopped",
                                                     self.timeout.as_secs()))),
        }
    }

    /// The error for `output`'s non-zero exit: its status and the end of
    /// its stderr.
    pub(super) fn exited(&self, output: &Output) -> AcpError {
        (self.fail)(format!("`{}` exited with {}: {}",
                            self.shown,
                            output.status,
                            stderr_tail(&output.stderr, NPM_STDERR_LINES)))
    }
}

/// `stderr`'s last `lines` lines, trimmed, behind a note of how many were
/// dropped. npm puts its error summary last, after many KB of notices.
pub(super) fn stderr_tail(stderr: &[u8], lines: usize) -> String {
    let text = String::from_utf8_lossy(stderr);
    let all: Vec<&str> = text.trim().lines().collect();
    let dropped = all.len().saturating_sub(lines);
    let kept = all[dropped..].join("\n");
    if dropped == 0 {
        kept
    }
    else {
        format!("({dropped} earlier lines omitted)\n{kept}")
    }
}

/// The absolute path of `install`'s package manager on `env`'s search path.
///
/// Resolved before spawning rather than inferred from a spawn error, so "npm
/// is not installed" is a fact about named directories and gets its own
/// error, which tells the user what to install.
fn installer(install: InstallMethod, env: &AdapterEnv) -> AcpResult<PathBuf> {
    resolve_program_on(env.search_path(), install.command)
        .ok_or(AcpError::InstallerNotFound { command: install.command, })
}

// Unix only: the fake `npm` and adapter are `sh` scripts made executable
// with Unix permission bits, which the Windows build cannot compile. Two
// attributes, not `cfg(all(test, unix))`: clippy's test exemption for
// `expect` recognises a plain `cfg(test)` only.
#[cfg(test)]
#[cfg(unix)]
mod tests;
