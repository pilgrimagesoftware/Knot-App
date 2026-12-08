use std::path::Path;

use super::{removal_for, remove_then_probe};
use crate::error::ProbeError;
use crate::parse::ListFormat;
use crate::probe::ProbePlan;
use crate::runner::ProbeCommand;
use crate::runner::stub::StubRunner;
use crate::scope::ConfigScope;
use crate::server::{ServerRow, Target};
use crate::state::ServerState;

fn plan(format: ListFormat) -> ProbePlan {
    let command =
        ProbeCommand::new("/opt/bin/claude",
                          vec!["mcp".to_owned(), "list".to_owned()],
                          Path::new("/projects/api")).with_env(vec![("PATH".to_owned(),
                                                                     "/opt/bin".to_owned())]);
    ProbePlan::Run { command,
                     format,
                     roots: None }
}

fn knot_copy(scopes: Vec<ConfigScope>) -> ServerRow {
    ServerRow::new("knot",
                   Target::Http { url: "http://127.0.0.1:8767/mcp".to_owned(), },
                   ServerState::NeedsAuthentication).with_scopes(scopes)
}

/// The probe's own program, folder and environment, so the removal edits the
/// configuration the probe read; one command per scope, the name after `--`.
#[test]
fn a_removal_names_each_scope_with_the_probes_program_folder_and_environment() {
    let removals = removal_for(&plan(ListFormat::ClaudeCode),
                               &knot_copy(vec![ConfigScope::Local, ConfigScope::User]));

    let labels: Vec<String> = removals.iter()
                                      .map(|removal| removal.command.label())
                                      .collect();
    assert_eq!(labels,
               ["/opt/bin/claude mcp remove --scope local -- knot",
                "/opt/bin/claude mcp remove --scope user -- knot"]);
    let scopes: Vec<ConfigScope> = removals.iter().map(|removal| removal.scope).collect();
    assert_eq!(scopes, [ConfigScope::Local, ConfigScope::User]);
    for removal in &removals {
        assert_eq!(removal.command.cwd, Path::new("/projects/api"));
        assert_eq!(removal.command.env,
                   [("PATH".to_owned(), "/opt/bin".to_owned())]);
    }
}

/// A name from foreign output is one argument, after `--`: never split, never
/// read as an option.
#[test]
fn a_hostile_name_stays_one_argument_after_the_separator() {
    let mut row = knot_copy(vec![ConfigScope::User]);
    row.name = "--scope project; rm -rf ~".to_owned();

    let removals = removal_for(&plan(ListFormat::ClaudeCode), &row);

    let args = &removals[0].command.args;
    assert_eq!(args.last().map(String::as_str),
               Some("--scope project; rm -rf ~"));
    let separator = args.iter().position(|arg| arg == "--");
    assert_eq!(separator, Some(args.len() - 2));
}

/// No known scope, or a CLI with no scoped remove wired: nothing to run,
/// rather than letting the CLI pick a scope.
#[test]
fn nothing_is_removed_without_a_scope_or_a_wired_cli() {
    assert_eq!(removal_for(&plan(ListFormat::ClaudeCode), &knot_copy(Vec::new())),
               Vec::new());
    assert_eq!(removal_for(&plan(ListFormat::Gemini),
                           &knot_copy(vec![ConfigScope::User])),
               Vec::new());
    assert_eq!(removal_for(&ProbePlan::Unsupported, &knot_copy(vec![ConfigScope::User])),
               Vec::new());
}

#[test]
fn removals_run_in_order_and_then_the_probe() {
    let runner = StubRunner::ok("github: https://a.example/mcp (HTTP) - ✔ Connected\n");
    let plan = plan(ListFormat::ClaudeCode);
    let removals = removal_for(&plan,
                               &knot_copy(vec![ConfigScope::Local, ConfigScope::User]));

    let outcome = remove_then_probe(&runner, &removals, &plan);
    let inventory = outcome.inventory.expect("a listing");

    let calls: Vec<String> = runner.calls().iter().map(ProbeCommand::label).collect();
    assert_eq!(calls,
               ["/opt/bin/claude mcp remove --scope local -- knot",
                "/opt/bin/claude mcp remove --scope user -- knot",
                "/opt/bin/claude mcp list"]);
    assert_eq!(inventory.rows().len(), 1);
    assert_eq!(outcome.failed.len(), 0);
}

/// One scope's failure does not stop the others (#570 review): a project
/// file the CLI cannot edit must not leave the user-scope copy behind. Every
/// removal runs, then the probe, and the failed scope is reported.
#[test]
fn a_failed_scope_does_not_stop_the_others() {
    let runner = StubRunner::new(|command: &ProbeCommand| {
        if command.args.contains(&"project".to_owned()) {
            return Err(ProbeError::Command { program: command.label(),
                                             output:  "cannot edit .mcp.json".to_owned(),
                                             code:    1, });
        }
        Ok("github: https://a.example/mcp (HTTP) - ✔ Connected\n".to_owned())
    });
    let plan = plan(ListFormat::ClaudeCode);
    let removals = removal_for(&plan,
                               &knot_copy(vec![ConfigScope::Project, ConfigScope::User]));

    let outcome = remove_then_probe(&runner, &removals, &plan);

    let calls: Vec<String> = runner.calls().iter().map(ProbeCommand::label).collect();
    assert_eq!(calls,
               ["/opt/bin/claude mcp remove --scope project -- knot",
                "/opt/bin/claude mcp remove --scope user -- knot",
                "/opt/bin/claude mcp list"]);
    assert!(outcome.inventory.is_ok(), "the probe still runs");
    let failed: Vec<ConfigScope> = outcome.failed.iter().map(|(scope, _)| *scope).collect();
    assert_eq!(failed, [ConfigScope::Project]);
}
