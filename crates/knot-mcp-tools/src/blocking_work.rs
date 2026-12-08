//! The tool work that waits on a process or a file: `git worktree add` for
//! `create-agent` and `create-worktree`, and saving the roster after a call
//! that changed it.
//!
//! Each runs in `spawn_blocking`, never on the async worker, and with no
//! lock held. The agent store's lock is the one the app's windows take to
//! draw, so a checkout or a file write under it stalls every other tool call
//! and the UI for as long as it takes.

use std::path::Path;

use knot_core::BenchAgent;
use knot_mcp::{ToolCallResult, ToolContent};

use crate::McpToolCatalog;
use crate::agents::{insert_agent, plan_agent};

impl McpToolCatalog {
    /// `create-agent`: checked and planned under the store's lock, the
    /// worktree made with no lock held, the agent inserted under it again.
    pub(crate) async fn create_agent_unlocked(&self, arguments: &serde_json::Value)
                                              -> ToolCallResult {
        let bench = self.available_bench();
        let plan = match plan_agent(&self.agents.lock(), arguments, &bench) {
            Ok(plan) => plan,
            Err(error) => return error,
        };
        let worktree = match plan.worktree() {
            Some(request) => {
                let request = request.clone();
                match blocking(move || request.create()).await {
                    Ok(Ok(folder)) => Some(folder),
                    Ok(Err(error)) | Err(error) => return error,
                }
            }
            None => None,
        };
        insert_agent(&mut self.agents.lock(), plan, worktree)
    }

    /// `create-worktree`, off the async worker.
    pub(crate) async fn create_worktree_unlocked(&self, arguments: &serde_json::Value)
                                                 -> ToolCallResult {
        let arguments = arguments.clone();
        blocking(move || crate::repos::create_worktree(&arguments)).await
                                                                   .unwrap_or_else(|error| error)
    }

    /// The bench templates whose folders are there now, for this call.
    ///
    /// Copied and filtered, not trimmed in place: a template whose folder is
    /// missing for a moment - an unmounted volume, a renamed repository -
    /// stays on the bench for the next call, and the folder check runs with
    /// the bench's lock released.
    fn available_bench(&self) -> Vec<BenchAgent> {
        let bench = self.bench_agents.lock().clone();
        bench.into_iter()
             .filter(|entry| Path::new(&entry.folder).is_dir())
             .collect()
    }

    /// Saves the roster after a call that changed it, and says so on
    /// `result` if the save failed.
    ///
    /// The change has already been made by then, so a failed save is not
    /// the call failing: answering with an error would invite a retry that
    /// makes it twice. The result stays a success with a warning that the
    /// change was applied but not saved.
    pub(crate) async fn persist_after(&self, mut result: ToolCallResult) -> ToolCallResult {
        let Some((installed, generation)) = self.updated_settings()
        else {
            return result;
        };
        let writes = std::sync::Arc::clone(&self.roster_writes);
        let saved = blocking(move || {
                        writes.write_if_newest(generation, || {
                                  installed.persist_roster()
                                           .map_err(|error| error.to_string())
                              })
                    }).await
                      .unwrap_or_else(|_| Err("the save did not finish".to_owned()));
        if let Err(error) = saved {
            eprintln!("knot-mcp-tools: change applied, roster not saved: {error}");
            result.content.push(ToolContent::text(format!(
                "Warning: the change was applied but could not be saved, so it will not \
                 survive a restart of Knot: {error}. Do not repeat the call."
            )));
        }
        result
    }
}

/// Roster saves, one at a time and never older over newer.
///
/// Each save runs on the blocking pool, and two can finish in either order.
/// A snapshot is numbered when it is taken - under the store's lock, so the
/// numbers follow the order the roster changed in - and a save whose
/// snapshot is older than the one last written is skipped: the file always
/// ends with the latest roster.
#[derive(Default)]
pub(crate) struct RosterWrites {
    taken:   std::sync::atomic::AtomicU64,
    written: parking_lot::Mutex<u64>,
}

impl RosterWrites {
    /// The generation for the next snapshot. Call it under the store's lock.
    pub(crate) fn next(&self) -> u64 {
        self.taken.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
    }

    /// Runs `write` for the snapshot of `generation` unless a newer one has
    /// been written already. Writes run one at a time: the lock is held for
    /// the write, which runs on the blocking pool, never on an async worker.
    pub(crate) fn write_if_newest<E>(&self, generation: u64,
                                     write: impl FnOnce() -> Result<(), E>)
                                     -> Result<(), E> {
        let mut written = self.written.lock();
        if *written >= generation {
            return Ok(());
        }
        write()?;
        *written = generation;
        Ok(())
    }
}

/// Runs `work` on the blocking pool. A task that could not finish - it
/// panicked, or the runtime is shutting down - is a tool error rather than
/// a panic in the server.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static)
                                     -> Result<T, ToolCallResult> {
    tokio::task::spawn_blocking(work).await.map_err(|error| {
                                               ToolCallResult::error(format!(
            "The work did not finish: \
                                                                        {error}"
        ))
                                           })
}

#[cfg(test)]
mod tests;
