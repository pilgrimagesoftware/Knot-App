//! Folds an ACP session's update stream into renderable panel state: the
//! message list with streaming text accumulation, tool-call cards, and
//! what the agent is waiting on the user for (permission requests and
//! question cards). Sibling to `gpui_terminal::TerminalView` (which
//! renders a `Grid`) rather than a mode inside it - this folds a
//! `knot_acp::SessionEvent` stream into a different data model entirely.
//!
//! `message` is what the list is made of, `state` is what a session's panel
//! holds and what the UI asks of it, `fold` is how the event stream changes
//! it, and `summary` groups a turn's contiguous tool calls for compact mode.
//! `pending_input` is what the agent is waiting on the user for, and
//! `question` a question card's answers and keyboard position.
//! `harness` tells a replayed user chunk the user typed from one the agent's
//! harness injected, and `context_summary` which compaction summaries the
//! user has opened. `times` keeps when each entry happened across a
//! restored session. `pins` keeps the messages the user pinned, and
//! `recall` the prompt the user can take back while its turn runs. `subagent`
//! keeps a subagent's updates inside the card of the call that launched it.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`.

mod context_summary;
mod fold;
mod harness;
mod message;
mod pending_input;
mod permission_subject;
mod pins;
mod question;
mod recall;
mod state;
mod subagent;
mod summary;
mod times;
mod turn_progress;

pub use message::PanelMessage;
pub use message::ShellCard;
pub use message::ShellDelivery;
pub use message::SubagentItem;
pub use message::ToolCallCard;
pub use pending_input::PendingInput;
pub use permission_subject::PermissionSubject;
pub use pins::{PinAuthor, PinnedMessage};
pub use question::{CardKey, FieldValue, QuestionState, Stop};
pub use recall::PromptDraft;
pub use state::PanelState;
pub use summary::ToolRunSummary;
// The session tests seed a log with a prompt's hash; nothing else outside
// this module needs to compute one.
#[cfg(test)]
pub use times::prompt_hash;
pub use times::{EntryTimes, TimedEntry};

#[cfg(test)]
mod tests;
