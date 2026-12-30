//! Panel-mode: the ACP-backed conversation view, split by what each part
//! is responsible for.
//!
//! - [`session`] starts, stops and probes the ACP connection.
//! - [`startup`] hands a fresh session its startup prompt and queues it.
//! - [`pane`] draws the conversation and the panes that replace it.
//! - [`pins`] draws the pin strip over the conversation.
//! - [`context_summary`] opens and closes a compaction summary.
//! - [`input`] draws the composer.
//! - [`lookup`] completes slash commands and skills inside the composer.
//! - [`prompt`] moves text from the composer to the agent.
//! - [`prompt_expansion`] inserts a library prompt chosen from the lookup.
//! - [`styling`] keeps the composer's styled runs in step with it.
//! - [`mentions`] lists the agent's files for the `@` lookup.
//! - [`attachments`] keeps a chip in the buffer in step with its row.
//! - [`shell`] runs a `!` command and hands its result to the next prompt.
//!
//! Every item here is an inherent method on
//! [`super::WorkspaceWindow`]; the modules carve the impl up by concern,
//! not by type.

mod attachments;
#[cfg(test)]
mod collapse_tests;
mod context_summary;
pub(super) mod find_bar;
pub(crate) mod input;
mod limit_hold;
pub(crate) mod lookup;
pub(in crate::workspace_window) mod marked;
mod mcp_launch;
pub(crate) mod mentions;
mod pane;
mod pins;
pub(crate) mod prompt;
mod prompt_expansion;
pub(super) mod prompt_inputs_sheet;
pub(super) mod question;
#[cfg(test)]
mod recall_tests;
pub(crate) mod reply;
#[cfg(test)]
mod reply_markdown_tests;
mod scroll_to_latest;
#[cfg(test)]
mod send_key_tests;
mod session;
#[cfg(test)]
pub(super) use mcp_launch::hook_environment;
pub(super) mod shell;
mod startup;
pub(crate) mod steer;
mod styling;
