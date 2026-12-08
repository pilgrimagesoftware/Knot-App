//! Removing a server from the agent CLI's own configuration (#549).
//!
//! The one write this crate makes, and only on the user's confirmed request:
//! a copy of Knot's own server that the user added to their CLI by hand
//! cannot sign in to Knot's local endpoint, and every other process running
//! that CLI keeps retrying it. Removing it is the CLI's own command, run with
//! the same program, folder and environment as the probe - so it edits the
//! configuration the probe read - and the probe then runs again, so the
//! section shows the result rather than assuming it.
//!
//! The name travels as an argument, never through a shell, and after `--`,
//! so a name from foreign output can neither run anything nor be read as an
//! option.

use crate::error::Result;
use crate::inventory::Inventory;
use crate::parse::ListFormat;
use crate::probe::{ProbePlan, probe};
use crate::runner::{McpRunner, ProbeCommand};
use crate::server::ServerRow;

/// The commands that remove `row` from every scope defining it, for the CLI
/// `plan` probes.
///
/// Empty when there is nothing to run: the CLI has no scoped remove command
/// Knot knows (only Claude Code's is wired), or no scope is known to define
/// the row - removing without one would let the CLI pick, which is the guess
/// this avoids.
#[must_use]
pub fn removal_for(plan: &ProbePlan, row: &ServerRow) -> Vec<ProbeCommand> {
    let ProbePlan::Run { command,
                         format: ListFormat::ClaudeCode,
                         .. } = plan
    else {
        return Vec::new();
    };

    row.scopes
       .iter()
       .map(|scope| {
           let args = ["mcp", "remove", "--scope", scope.as_str(), "--", &row.name];
           ProbeCommand::new(command.program.clone(),
                             args.iter().map(|arg| (*arg).to_owned()).collect(),
                             command.cwd.clone()).with_env(command.env.clone())
       })
       .collect()
}

/// Runs each of `removals` in turn, then probes again.
///
/// Blocking, like [`probe`].
///
/// # Errors
///
/// The first removal that fails, before anything after it runs: the section
/// then shows why, beside the rows it still has. Otherwise whatever the probe
/// returns.
pub fn remove_then_probe(runner: &dyn McpRunner, removals: &[ProbeCommand], plan: &ProbePlan)
                         -> Result<Inventory> {
    for removal in removals {
        runner.run(removal)?;
    }

    probe(runner, plan)
}

#[cfg(test)]
mod tests;
