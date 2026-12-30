//! Installing a missing ACP adapter into Knot's own npm prefix (#558).
//!
//! Per design.md decision 6 the install runs silently, with no confirmation
//! prompt - the adapter is Knot-published configuration, not arbitrary
//! user-supplied code. It never runs with elevated privileges: npm's global
//! prefix may belong to root, so the install goes into a prefix the user
//! owns instead of asking for one they don't.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::{Output, Stdio};
use std::time::Duration;

use knot_acp::{AcpError, Result as AcpResult};
use knot_agent_launch::{AdapterEnv, InstallMethod};
use knot_core::exec_path::resolve_program_on;
use tokio::process::Command;

#[cfg(unix)]
use self::npm_tree::NpmTree;
use crate::consts::{NPM_INSTALL_TIMEOUT, NPM_STDERR_LINES};

#[cfg(unix)]
pub(super) mod npm_tree;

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
        let started = |error| (self.fail)(format!("failed to run `{shown}`: {error}"));
        let mut command = Command::new(program);
        command.args(args)
               // npm runs under `node`, which may itself live only in
               // a directory the GUI's PATH misses.
               .env("PATH", self.env.search_path())
               // What `output()` would set up: no stdin, both
               // outputs captured.
               .stdin(Stdio::null())
               .stdout(Stdio::piped())
               .stderr(Stdio::piped())
               // Dropping the wait below drops the child: this
               // makes that kill it instead of leaving npm
               // running unwatched.
               .kill_on_drop(true);
        // At the head of its own process group, so the scripts npm starts
        // can be killed with it; see `npm_tree`.
        #[cfg(unix)]
        command.process_group(0);
        let child = command.spawn().map_err(started)?;
        let pid = child.id();
        // Pinned here rather than moved into `timeout`, so a timed-out child
        // is still alive - and its process tree still traceable - until
        // after `tree.kill()` has run.
        let wait = child.wait_with_output();
        tokio::pin!(wait);
        // Declared after `wait`, so dropped before it: a cancelled call kills
        // npm's group first, then npm.
        #[cfg(unix)]
        let tree = NpmTree::new(&npm_tree::RUNNING, pid);
        #[cfg(windows)]
        let tree = NpmTree(pid);
        match tokio::time::timeout(self.timeout, &mut wait).await {
            Ok(Ok(output)) => {
                tree.finished();
                Ok(output)
            }
            Ok(Err(error)) => Err(started(error)),
            Err(_elapsed) => {
                tree.kill().await;
                Err((self.fail)(format!("`{shown}` did not finish within {}s and was stopped",
                                        self.timeout.as_secs())))
            }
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

/// Kills the processes `pid` started, before `kill_on_drop` kills `pid`.
///
/// On Windows npm is `npm.cmd`, so `pid` is the `cmd.exe` running it and
/// `node` is its child, which killing `cmd.exe` alone leaves running (r597
/// on #614). `taskkill /T` follows the tree while its root still lives.
/// Best effort: a failure is logged, and the root is still killed.
#[cfg(windows)]
async fn kill_tree(pid: Option<u32>) {
    let Some(pid) = pid
    else {
        return;
    };
    let Some(program) = taskkill_path(std::env::var_os("SystemRoot"))
    else {
        eprintln!("knot-terminal: npm's process tree (pid {pid}) not killed: SystemRoot is unset \
                   or not an absolute path");
        return;
    };
    if let Err(error) = taskkill(&program, pid).await {
        eprintln!("knot-terminal: killing npm's process tree (pid {pid}) failed: {error}");
    }
}

/// `taskkill.exe` in the System32 under `system_root`, the value of
/// `%SystemRoot%`. `None` when that is unset or not absolute.
///
/// Never the bare name: Windows looks for that beside Knot's own executable
/// before System32, so a planted `taskkill.exe` would run instead (#629). A
/// relative root would be looked up from the current directory, which is no
/// better.
#[cfg(windows)]
fn taskkill_path(system_root: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let root = system_root.map(PathBuf::from)
                          .filter(|root| root.is_absolute())?;
    Some(root.join("System32").join("taskkill.exe"))
}

/// Runs `program`, a `taskkill`, on `pid` and everything below it. A non-zero
/// exit is an error naming the status.
#[cfg(windows)]
async fn taskkill(program: &std::path::Path, pid: u32) -> std::io::Result<()> {
    let status = Command::new(program).args(["/T", "/F", "/PID", &pid.to_string()])
                                      .stdin(Stdio::null())
                                      .stdout(Stdio::null())
                                      .stderr(Stdio::null())
                                      .status()
                                      .await?;
    if status.success() {
        Ok(())
    }
    else {
        Err(std::io::Error::other(format!("taskkill exited with {status}")))
    }
}

/// The Windows twin of `npm_tree::NpmTree`: only a timeout ends the tree.
#[cfg(windows)]
struct NpmTree(Option<u32>);

#[cfg(windows)]
impl NpmTree {
    fn finished(self) {}

    async fn kill(self) {
        kill_tree(self.0).await;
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

/// What to spawn for the adapter `command`: the bare name on Unix, where
/// the spawn searches the `PATH` it is given. On Windows the spawn only
/// tries `.exe`, and npm installs adapters as `.cmd` shims, so the shim is
/// resolved on `env`'s search path first (#585). Unresolved, the bare name
/// is spawned anyway, so a missing adapter still fails with `NotFound` and
/// is installed.
pub(super) fn adapter_program(command: &str, env: &AdapterEnv) -> std::ffi::OsString {
    if cfg!(windows)
       && let Some(resolved) = resolve_program_on(env.search_path(), command)
    {
        return resolved.into_os_string();
    }
    command.into()
}

// Unix only: the fake `npm` and adapter are `sh` scripts made executable
// with Unix permission bits, which the Windows build cannot compile. Two
// attributes, not `cfg(all(test, unix))`: clippy's test exemption for
// `expect` recognises a plain `cfg(test)` only.
#[cfg(test)]
#[cfg(unix)]
mod tests;

// The Windows twin: `.cmd` and PowerShell fakes, run on the windows-latest
// CI job.
#[cfg(test)]
#[cfg(windows)]
mod windows_tests;
