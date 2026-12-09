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
//!
//! Only the agent folder's own `.mcp.json` is a project scope here: run from
//! the folder, `claude mcp remove --scope project` does not reach an
//! ancestor's, which the CLI still lists (see [`crate::launch`]).

use crate::error::{ProbeError, Result};
use crate::inventory::Inventory;
use crate::parse::ListFormat;
use crate::probe::{ProbePlan, probe};
use crate::runner::{McpRunner, ProbeCommand};
use crate::scope::ConfigScope;
use crate::server::ServerRow;

/// The command that removes a server from one scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedRemoval {
    pub scope:   ConfigScope,
    pub command: ProbeCommand,
}

/// What a removal did: the fresh listing that followed it, and each scope
/// whose removal failed.
#[derive(Debug)]
pub struct RemovalOutcome {
    pub inventory: Result<Inventory>,
    pub failed:    Vec<(ConfigScope, ProbeError)>,
}

/// The commands that remove `row` from every scope defining it, for the CLI
/// `plan` probes.
///
/// Empty when there is nothing to run: the CLI has no scoped remove command
/// Knot knows (only Claude Code's is wired), or no scope is known to define
/// the row - removing without one would let the CLI pick, which is the guess
/// this avoids.
#[must_use]
pub fn removal_for(plan: &ProbePlan, row: &ServerRow) -> Vec<ScopedRemoval> {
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
           let command = ProbeCommand::new(command.program.clone(),
                                           args.iter().map(|arg| (*arg).to_owned()).collect(),
                                           command.cwd.clone()).with_env(command.env.clone());
           ScopedRemoval { scope: *scope,
                           command }
       })
       .collect()
}

/// Runs each of `removals`, then probes again.
///
/// Each scope's removal runs whatever happened to the others: a failure in
/// one scope - a project file the CLI cannot edit, say - must not leave the
/// copy in another scope behind. The probe runs after all of them, so the
/// section shows what is actually left, beside the scopes that failed.
///
/// Blocking, like [`probe`].
#[must_use]
pub fn remove_then_probe(runner: &dyn McpRunner, removals: &[ScopedRemoval], plan: &ProbePlan)
                         -> RemovalOutcome {
    let failed = removals.iter()
                         .filter_map(|removal| {
                             runner.run(&removal.command)
                                   .err()
                                   .map(|error| (removal.scope, error))
                         })
                         .collect();

    RemovalOutcome { inventory: probe(runner, plan),
                     failed }
}

#[cfg(test)]
mod tests;
