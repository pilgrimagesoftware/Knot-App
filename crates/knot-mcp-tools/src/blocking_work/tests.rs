//! The blocking work behind `create-agent`, `create-worktree` and saving the
//! roster, through the catalog (smell review 12-08, findings 1 and 2).

use std::sync::Arc;

use knot_agents::{AgentStore, CreateOptions};
use knot_core::BenchAgent;
use knot_mcp::{ToolCallResult, ToolCatalog};
use knot_messaging::NoopNotifier;
use parking_lot::Mutex;
use serde_json::json;
use tokio::sync::watch;
use uuid::Uuid;

use crate::{McpToolCatalog, consts};

struct Fixture {
    catalog: McpToolCatalog,
    caller:  Uuid,
    folder:  tempfile::TempDir,
}

/// A settings surface whose documents are written under its own temporary
/// root, as the Bench window's writes are.
struct LiveSettings {
    shared: knot_core::SharedSettings,
    _root:  tempfile::TempDir,
}

fn live_settings() -> LiveSettings {
    let root = tempfile::tempdir().expect("a temporary settings root");
    LiveSettings { shared: knot_core::SharedSettings::new(knot_core::Settings::with_store_root(root.path())),
                   _root:  root }
}

fn fixture() -> Fixture {
    let mut store = AgentStore::new();
    let caller = store.create("/tmp/caller", CreateOptions::default());
    let (_tx, repos) = watch::channel(Vec::new());
    let catalog = McpToolCatalog::new(Arc::new(Mutex::new(store)), repos, Arc::new(NoopNotifier));
    Fixture { catalog,
              caller,
              folder: tempfile::tempdir().expect("a temporary folder") }
}

impl Fixture {
    async fn create(&self, extra: serde_json::Value) -> ToolCallResult {
        let mut arguments = json!({ "agentId": self.caller.to_string(), "name": "Helper",
                                    "agentType": "claude",
                                    "repoPath": self.folder.path().display().to_string() });
        for (key, value) in extra.as_object().expect("an object") {
            arguments[key] = value.clone();
        }
        self.catalog.call(consts::CREATE_AGENT, arguments).await
    }

    async fn describe(&self) -> String {
        let arguments = json!({ "agentId": self.caller.to_string(), "includeTemplates": true });
        text(&self.catalog.call(consts::DESCRIBE_AGENTS, arguments).await)
    }

    fn agents(&self) -> usize {
        self.catalog.agents.lock().agents().len()
    }
}

fn text(result: &ToolCallResult) -> String {
    serde_json::to_string(&result.content).expect("the content serializes")
}

/// The agent exists once `create-agent` has run, so a save that fails
/// afterwards must not turn the call into an error: an agent told it failed
/// would create the agent again. It is a success, with a warning.
#[tokio::test]
async fn a_change_that_cannot_be_saved_is_applied_and_reported_as_such() {
    let mut fixture = fixture();
    // A store root that is a file: every write under it fails.
    let blocked = tempfile::NamedTempFile::new().expect("a temporary file");
    fixture.catalog = fixture.catalog
                             .with_settings(knot_core::SharedSettings::new(
        knot_core::Settings::with_store_root(blocked.path()),
    ));

    let result = fixture.create(json!({})).await;

    assert_eq!(result.is_error, None, "{}", text(&result));
    assert_eq!(fixture.agents(), 2, "the agent was created");
    assert!(text(&result).contains("could not be saved"),
            "{}",
            text(&result));
}

/// A bench template whose folder is missing at the moment of an unrelated
/// call is not taken off the bench.
#[tokio::test]
async fn a_bench_template_whose_folder_is_missing_stays_on_the_bench() {
    let mut fixture = fixture();
    let settings = live_settings();
    fixture.catalog = fixture.catalog.with_settings(settings.shared.clone());
    let present = BenchAgent::new(Uuid::new_v4(),
                                  "Present",
                                  None,
                                  fixture.folder.path().display().to_string());
    let missing = BenchAgent::new(Uuid::new_v4(), "Missing", None, "/nonexistent/knot-bench");
    settings.shared
            .write(|settings| settings.bench_agents = vec![present.clone(), missing.clone()]);

    let result = fixture.create(json!({ "benchAgentId": present.id.to_string() }))
                        .await;
    assert_eq!(result.is_error, None, "{}", text(&result));

    let refused = fixture.create(json!({ "benchAgentId": missing.id.to_string() }))
                         .await;
    assert_eq!(refused.is_error,
               Some(true),
               "a missing folder is not deployed");
    assert_eq!(fixture.catalog.bench_agents(),
               vec![present, missing],
               "the bench is as it was");
}

/// A template added through the bench store while the catalog is live is
/// listed by `describe-agents` and deployed by `create-agent`, with no
/// restart in between (#591). The catalog is built first, as the MCP server
/// is at launch; the template arrives afterwards, as one saved from the
/// Bench window does.
#[tokio::test]
async fn a_template_added_while_running_is_listed_and_deployable() {
    let mut fixture = fixture();
    let settings = live_settings();
    fixture.catalog = fixture.catalog.with_settings(settings.shared.clone());
    let template = BenchAgent::new(Uuid::new_v4(),
                                   "Added later",
                                   None,
                                   fixture.folder.path().display().to_string());
    assert!(!fixture.describe().await.contains(&template.id.to_string()),
            "not on the bench yet");

    settings.shared
            .write_persisting(|settings| settings.add_bench_agent(template.clone()))
            .expect("the bench store saves the template");

    let described = fixture.describe().await;
    assert!(described.contains(&template.id.to_string()),
            "describe-agents lists the new template: {described}");
    let created = fixture.create(json!({ "benchAgentId": template.id.to_string() }))
                         .await;
    assert_eq!(created.is_error, None, "{}", text(&created));
    assert_eq!(fixture.agents(), 2, "the template was deployed");
}

/// Editing or removing a template while the catalog is live reaches the
/// tools too: the new name is what `describe-agents` reports, and a removed
/// template is neither listed nor deployable.
#[tokio::test]
async fn an_edited_or_removed_template_is_seen_without_a_restart() {
    let mut fixture = fixture();
    let settings = live_settings();
    fixture.catalog = fixture.catalog.with_settings(settings.shared.clone());
    let template = BenchAgent::new(Uuid::new_v4(),
                                   "Before",
                                   None,
                                   fixture.folder.path().display().to_string());
    settings.shared
            .write_persisting(|settings| settings.add_bench_agent(template.clone()))
            .expect("the bench store saves the template");

    settings.shared
            .write_persisting(|settings| settings.update_bench_agent(template.id, "After", None))
            .expect("the bench store saves the edit");
    let described = fixture.describe().await;
    assert!(described.contains("After") && !described.contains("Before"),
            "describe-agents reports the edited name: {described}");

    settings.shared
            .write_persisting(|settings| settings.remove_bench_agent(template.id))
            .expect("the bench store saves the removal");
    assert!(!fixture.describe().await.contains(&template.id.to_string()),
            "a removed template is not listed");
    let refused = fixture.create(json!({ "benchAgentId": template.id.to_string() }))
                         .await;
    assert_eq!(refused.is_error,
               Some(true),
               "a removed template is not deployed");
    assert_eq!(fixture.agents(), 1);
}

/// `createWorktree` through the catalog: the worktree is made, off the
/// async worker, and the agent is created in it.
#[tokio::test]
async fn an_agent_is_created_in_the_worktree_made_for_it() {
    let fixture = fixture();
    let repo = fixture.folder.path();
    let git = |args: &[&str]| {
        knot_git::Runner::new(repo).run(args).expect("git runs");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "test@example.com"]);
    git(&["config", "user.name", "Test"]);
    git(&["config", "commit.gpgsign", "false"]);
    std::fs::write(repo.join("seed.txt"), "seed\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "init"]);

    let result = fixture.create(json!({ "createWorktree": true, "branchName": "feature" }))
                        .await;

    assert_eq!(result.is_error, None, "{}", text(&result));
    let store = fixture.catalog.agents.lock();
    let created = store.agents()
                       .iter()
                       .find(|agent| agent.name == "Helper")
                       .expect("the agent was created");
    assert!(std::path::Path::new(&created.folder).join("seed.txt")
                                                 .is_file(),
            "it sits in the new worktree: {}",
            created.folder);
    assert_ne!(std::path::Path::new(&created.folder), repo);
}

/// Two saves finishing out of order: the older snapshot, landing after the
/// newer one, is not written over it.
#[test]
fn an_older_snapshot_never_overwrites_a_newer_one() {
    let writes = crate::blocking_work::RosterWrites::default();
    let (older, newer) = (writes.next(), writes.next());
    let mut written = Vec::new();

    writes.write_if_newest::<()>(newer, || {
              written.push(newer);
              Ok(())
          })
          .unwrap();
    writes.write_if_newest::<()>(older, || {
              written.push(older);
              Ok(())
          })
          .unwrap();

    assert_eq!(written, [newer], "the older snapshot was skipped");
}

/// A save that failed leaves nothing written, so an older snapshot after it
/// is still written: the file gets the newest roster that could be saved.
#[test]
fn a_failed_save_does_not_hold_back_an_older_one() {
    let writes = crate::blocking_work::RosterWrites::default();
    let (older, newer) = (writes.next(), writes.next());
    let mut written = Vec::new();

    assert!(writes.write_if_newest(newer, || Err("disk full")).is_err());
    writes.write_if_newest::<()>(older, || {
              written.push(older);
              Ok(())
          })
          .unwrap();

    assert_eq!(written, [older]);
}
