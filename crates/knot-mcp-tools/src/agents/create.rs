use knot_agents::{AgentStore, CompanionOrigin, CreateOptions};
use knot_core::BenchAgent;
use knot_mcp::ToolCallResult;
use uuid::Uuid;

use crate::args::{optional_bool, optional_str, path_text, require_str};
use crate::lookup::agent_not_found;
use crate::responses::{CreateAgentResponse, success};

struct ResolvedCreateFields {
    name:          Option<String>,
    icon:          Option<String>,
    agent_type:    Option<String>,
    repo_path:     Option<String>,
    shell_command: Option<String>,
    persona_id:    Option<Uuid>,
}

fn resolve_fields(arguments: &serde_json::Value, bench: Option<&BenchAgent>)
                  -> ResolvedCreateFields {
    ResolvedCreateFields { name:          optional_str(arguments, "name").map(str::to_string)
                                                                         .or_else(|| {
                                                                             bench.map(|value| {
                                                                                      value.name
                                                                                           .clone()
                                                                                  })
                                                                         }),
                           icon:          optional_str(arguments, "icon").map(str::to_string)
                                                                         .or_else(|| {
                                                                             bench.map(|value| {
                                                                                      value.avatar
                                                                                           .clone()
                                                                                  })
                                                                         }),
                           agent_type:
                               optional_str(arguments, "agentType").map(str::to_string)
                                                                   .or_else(|| {
                                                                       bench.map(|value| {
                                                                                value.agent_type
                                                                                     .clone()
                                                                            })
                                                                   }),
                           repo_path:     optional_str(arguments, "repoPath").map(str::to_string)
                                                                             .or_else(|| {
                                                                                 bench.map(|value| {
                                                                                     value.folder
                                                                                          .clone()
                                                                                 })
                                                                             }),
                           shell_command:
                               optional_str(arguments, "command").map(str::to_string)
                                                                 .or_else(|| {
                                                                     bench.and_then(|value| {
                                                                              value.shell_command
                                                                                   .clone()
                                                                          })
                                                                 }),
                           persona_id:
                               optional_str(arguments, "personaId").and_then(|value| {
                                                                       Uuid::parse_str(value).ok()
                                                                   })
                                                                   .or_else(|| {
                                                                       bench.and_then(|value| {
                                                                                value.persona_id
                                                                            })
                                                                   }), }
}

/// A `create-agent` call that has been checked and is ready to run: who
/// asked, what to create, and the worktree to make for it, if any.
///
/// Split from the insertion so the worktree - a `git worktree add`, which
/// can take seconds on a large repository - is made with no lock held.
pub(crate) struct AgentPlan {
    created_by:     Uuid,
    fields:         ResolvedCreateFields,
    folder:         String,
    worktree:       Option<WorktreeRequest>,
    companion:      bool,
    startup_prompt: Option<knot_core::StartupPrompt>,
}

/// A worktree `create-agent` was asked to make.
#[derive(Clone)]
pub(crate) struct WorktreeRequest {
    repo_path: String,
    branch:    String,
    path:      Option<String>,
}

impl WorktreeRequest {
    /// Makes the worktree and returns its folder. Runs git: call it off the
    /// async worker, and with no lock held.
    pub(crate) fn create(&self) -> Result<String, ToolCallResult> {
        crate::repos::create_worktree_path(&self.repo_path, &self.branch, self.path.as_deref())
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|error| ToolCallResult::error(format!("Failed to create worktree: {error}")))
    }
}

impl AgentPlan {
    /// The worktree to make before the agent can be inserted, if any.
    pub(crate) fn worktree(&self) -> Option<&WorktreeRequest> {
        self.worktree.as_ref()
    }
}

/// Creates an agent: [`plan_agent`], the worktree, then [`insert_agent`],
/// in one call, for the tests of the three together. The catalog runs them
/// apart, so the worktree is made with no lock held.
#[cfg(test)]
pub(crate) fn create_agent(store: &mut AgentStore, arguments: &serde_json::Value,
                           bench_agents: &[BenchAgent])
                           -> ToolCallResult {
    let plan = match plan_agent(store, arguments, bench_agents) {
        Ok(plan) => plan,
        Err(error) => return error,
    };
    let folder = match plan.worktree().map(WorktreeRequest::create) {
        Some(Ok(folder)) => Some(folder),
        Some(Err(error)) => return error,
        None => None,
    };
    insert_agent(store, plan, folder)
}

/// Checks a `create-agent` call against the store and the bench, and works
/// out what it will create. Reads only.
pub(crate) fn plan_agent(store: &AgentStore, arguments: &serde_json::Value,
                         bench_agents: &[BenchAgent])
                         -> Result<AgentPlan, ToolCallResult> {
    let agent_id_str = require_str(arguments, "agentId")?;
    let Ok(created_by) = Uuid::parse_str(agent_id_str)
    else {
        return Err(agent_not_found(store, agent_id_str));
    };
    let bench = match optional_str(arguments, "benchAgentId") {
        Some(id_str) => {
            let Ok(bench_id) = Uuid::parse_str(id_str)
            else {
                return Err(ToolCallResult::error(format!("Bench agent not found: {id_str}")));
            };
            match bench_agents.iter().find(|bench| bench.id == bench_id) {
                Some(bench) => Some(bench),
                None => {
                    return Err(ToolCallResult::error(format!("Bench agent not found: {id_str}")));
                }
            }
        }
        None => None,
    };
    let mut fields = resolve_fields(arguments, bench);

    let mut missing = Vec::new();
    if fields.name.is_none() {
        missing.push("name");
    }
    if fields.agent_type.is_none() {
        missing.push("agentType");
    }
    if fields.repo_path.is_none() {
        missing.push("repoPath");
    }
    if !missing.is_empty() {
        return Err(ToolCallResult::error(format!("Missing required parameters: {}. Provide these or use benchAgentId to deploy from a template.",
                                                 missing.join(", "))));
    }

    let create_worktree = optional_bool(arguments, "createWorktree").unwrap_or(false);
    let branch_name = optional_str(arguments, "branchName");
    let worktree_path = optional_str(arguments, "worktreePath").filter(|path| !path.is_empty());
    if create_worktree && branch_name.is_none_or(str::is_empty) {
        return Err(ToolCallResult::error("Missing required parameter: branchName"));
    }
    // A location with no worktree to put there would be dropped, and the
    // caller would go on believing its agent sits where it asked (#342).
    if worktree_path.is_some() && !create_worktree {
        return Err(ToolCallResult::error("worktreePath requires createWorktree: true"));
    }
    let companion = optional_bool(arguments, "companion").unwrap_or(false);
    if companion
       && !fields.agent_type
                 .as_deref()
                 .is_some_and(knot_core::agent_type::is_shell)
    {
        return Err(ToolCallResult::error("Companion agents must use agentType=shell"));
    }

    // Taken rather than unwrapped: the `missing` check above already proves
    // `repo_path` is present, and `branch_name` is present whenever
    // `create_worktree` is - but nothing tied either to its check, so
    // reordering this function reintroduced a panic. The compiler holds the
    // pairing now, and these arms are the checks' own messages.
    let Some(repo_path) = fields.repo_path.take()
    else {
        return Err(ToolCallResult::error("Missing required parameter: repoPath"));
    };
    // After the bench fallback, so a template's folder is held to the same
    // rule as one the caller passed.
    path_text("repoPath", &repo_path)?;
    if let Some(path) = worktree_path {
        path_text("worktreePath", path)?;
    }
    let worktree = match (create_worktree, branch_name) {
        (true, Some(branch)) => Some(WorktreeRequest { repo_path: repo_path.clone(),
                                                       branch:    branch.to_owned(),
                                                       path:      worktree_path.map(str::to_owned), }),
        (true, None) => {
            return Err(ToolCallResult::error("Missing required parameter: branchName"));
        }
        (false, _) => None,
    };
    Ok(AgentPlan { created_by,
                   fields,
                   folder: repo_path,
                   worktree,
                   companion,
                   startup_prompt: bench.and_then(|entry| entry.startup_prompt.clone()) })
}

/// Inserts the agent `plan` describes, in `worktree` when one was made for
/// it, else in the plan's folder.
pub(crate) fn insert_agent(store: &mut AgentStore, plan: AgentPlan, worktree: Option<String>)
                           -> ToolCallResult {
    let AgentPlan { created_by,
                    fields,
                    folder,
                    companion,
                    startup_prompt,
                    .. } = plan;
    let id = store.create(worktree.unwrap_or(folder),
                          CreateOptions { name: fields.name,
                                          avatar: fields.icon,
                                          agent_type: fields.agent_type,
                                          shell_command: fields.shell_command,
                                          persona_id: fields.persona_id,
                                          created_by: Some(created_by),
                                          is_companion: companion,
                                          // Another agent asked for it, not
                                          // the user.
                                          companion_origin:
                                              companion.then_some(CompanionOrigin::Other),
                                          insert_after: None,
                                          workspace_id: None,
                                          // Active, not the dialog's
                                          // `Passive` default: an agent
                                          // created over MCP was asked for
                                          // by another agent, and there is
                                          // no user to select its row.
                                          activation_mode: knot_core::ActivationMode::Active,
                                          // A bench entry's startup prompt is
                                          // deployed with it, in the form the
                                          // entry holds it, per
                                          // `agent-lifecycle`'s "Bench
                                          // deployment".
                                          startup_prompt,
                                          // Registry metadata is not yet a
                                          // `create-agent` argument; an
                                          // agent created over MCP starts
                                          // undescribed and untagged.
                                          ..Default::default() });
    success(&CreateAgentResponse { success:  true,
                                   agent_id: Some(id.to_string()),
                                   message:  "Agent created successfully".to_string(), })
}
