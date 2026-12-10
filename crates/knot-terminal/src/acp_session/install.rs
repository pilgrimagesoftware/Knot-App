//! Installing a missing ACP adapter into Knot's own npm prefix (#558).
//!
//! Per design.md decision 6 the install runs silently, with no confirmation
//! prompt - the adapter is Knot-published configuration, not arbitrary
//! user-supplied code. It never runs with elevated privileges: npm's global
//! prefix may belong to root, so the install goes into a prefix the user
//! owns instead of asking for one they don't.

use std::path::PathBuf;

use knot_acp::{AcpError, Result as AcpResult};
use knot_agent_launch::{AdapterEnv, InstallMethod};
use knot_core::exec_path::resolve_program_on;
use tokio::process::Command;

/// Runs `install` into `env`'s prefix, to completion.
pub(super) async fn run_install(install: InstallMethod, env: &AdapterEnv) -> AcpResult<()> {
    let prefix = env.prefix().ok_or_else(|| {
                                  AcpError::InstallFailed("no home directory to install the \
                                                          adapter into"
                                                                       .to_owned())
                              })?;
    let program = installer(install, env)?;
    let args = install.install_args(prefix);
    let shown = || {
        let args: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
        format!("{} {}", install.command, args.join(" "))
    };
    let output = Command::new(program).args(&args)
                                      // npm runs under `node`, which may itself live only in a
                                      // directory the GUI's PATH misses.
                                      .env("PATH", env.search_path())
                                      .output()
                                      .await
                                      .map_err(|error| {
                                          AcpError::InstallFailed(format!("failed to run `{}`: \
                                                                           {error}",
                                                                          shown()))
                                      })?;
    if !output.status.success() {
        return Err(AcpError::InstallFailed(format!(
            "`{}` exited with {}: {}",
            shown(),
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(())
}

/// The absolute path of `install`'s package manager on `env`'s search path.
///
/// Resolved before spawning rather than inferred from a spawn error, so "npm
/// is not installed" is a fact about named directories and gets its own
/// error, which tells the user what to install.
pub(super) fn installer(install: InstallMethod, env: &AdapterEnv) -> AcpResult<PathBuf> {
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
