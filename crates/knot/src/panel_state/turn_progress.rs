//! How long the agent's current turn has run and roughly how many tokens it
//! has moved, for the line beside the working indicator (#35) - Claude
//! Code's own "(42s · 1.2k tokens · esc to interrupt)".
//!
//! The elapsed time is exact: the panel knows when the turn started. The
//! token count is the larger of two readings of the same thing - what the
//! turn has sent and received (#531):
//!
//! - **Measured**: how far the context window has grown during the turn, from
//!   the agent's `usage_update` readings. Claude Code's adapter reports one on
//!   every assistant message, so this covers tool results and thinking, which
//!   never reach the panel as text. A reading below the last one (the context
//!   was compacted) starts a new baseline rather than subtracting.
//! - **Estimated**: everything the turn streamed to the panel at the usual four
//!   characters to a token - the agent's and its subagents' text, and each tool
//!   call's input and output. This is what an agent that sends no
//!   `usage_update` gets, and it covers subagent work, whose context is not the
//!   session's.
//!
//! The first version counted only the agent's prose, so a turn that spent
//! minutes in tool calls read "~60 tokens". The label keeps its "~": neither
//! reading is a billed count.

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use knot_acp::ToolCallContent;

use super::PanelState;
use super::message::ToolCallCard;
use crate::consts::CHARS_PER_TOKEN;

/// The current turn's progress, while one is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnProgress {
    pub elapsed:       Duration,
    /// See [`TurnTally::approx_tokens`].
    pub approx_tokens: usize,
}

/// What the running turn has sent and received so far, from which its token
/// count is read. Reset by each prompt.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct TurnTally {
    /// Characters of agent and subagent text streamed this turn.
    text_chars:      usize,
    /// Each tool call's input and output size, by call id. A map, not a
    /// running sum, because an update's `content` replaces the card's
    /// wholesale: a terminal call that streams its output in ten updates
    /// would otherwise count its first lines ten times.
    tool_chars:      HashMap<String, usize>,
    /// The last context occupancy the agent reported, the baseline for the
    /// next reading's growth.
    context_reading: Option<u64>,
    /// How far the context has grown this turn, across compactions.
    context_growth:  u64,
}

impl TurnTally {
    /// A fresh tally for a turn starting with `context_used` tokens in the
    /// context window, when the agent has reported it.
    pub(super) fn starting_at(context_used: Option<u64>) -> Self {
        Self { context_reading: context_used,
               ..Self::default() }
    }

    pub(super) fn add_text(&mut self, text: &str) {
        self.text_chars += text.chars().count();
    }

    /// Records `card`'s current size, replacing what it measured before.
    pub(super) fn measure_tool_call(&mut self, card: &ToolCallCard) {
        self.record_tool_call(&card.id, tool_call_chars(card));
    }

    /// As [`Self::measure_tool_call`], for a size measured while the card
    /// was borrowed from the state that owns this tally.
    pub(super) fn record_tool_call(&mut self, id: &str, chars: usize) {
        match self.tool_chars.get_mut(id) {
            Some(size) => *size = chars,
            None => {
                self.tool_chars.insert(id.to_owned(), chars);
            }
        }
    }

    /// Folds in a `usage_update` reading of `used` context tokens.
    pub(super) fn note_context(&mut self, used: u64) {
        if let Some(previous) = self.context_reading {
            self.context_growth += used.saturating_sub(previous);
        }
        self.context_reading = Some(used);
    }

    /// The larger of the context's measured growth and the estimate over
    /// everything streamed; see the module docs for why both.
    pub(super) fn approx_tokens(&self) -> usize {
        let streamed = self.text_chars + self.tool_chars.values().sum::<usize>();
        let estimated = streamed.div_ceil(CHARS_PER_TOKEN);
        let measured = usize::try_from(self.context_growth).unwrap_or(usize::MAX);
        estimated.max(measured)
    }
}

/// A tool call's input and output, in characters. A diff counts only when
/// the call carried no input: an edit's input already holds the text the
/// diff shows. A terminal block is an id, not output.
pub(super) fn tool_call_chars(card: &ToolCallCard) -> usize {
    let input = card.raw_input
                    .as_ref()
                    .map_or(0, |input| input.to_string().chars().count());
    let output: usize =
        card.content
            .iter()
            .map(|item| match item {
                ToolCallContent::Text(text) => text.chars().count(),
                ToolCallContent::Diff { new_text, .. } if card.raw_input.is_none() => {
                    new_text.chars().count()
                }
                ToolCallContent::Diff { .. } | ToolCallContent::Terminal { .. } => 0,
            })
            .sum();
    input + output
}

impl PanelState {
    /// The running turn's progress at `now`, or `None` with no turn running.
    pub fn turn_progress(&self, now: SystemTime) -> Option<TurnProgress> {
        if !self.turn_active {
            return None;
        }
        let started = self.turn_started_at?;
        Some(TurnProgress { elapsed:       now.duration_since(started).unwrap_or_default(),
                            approx_tokens: self.turn_tally.approx_tokens(), })
    }
}

impl TurnProgress {
    /// "42s · ~1.2k tokens" - or just the time before anything is counted.
    pub fn label(self) -> String {
        let elapsed = format_elapsed(self.elapsed);
        if self.approx_tokens == 0 {
            return elapsed;
        }
        knot_core::l10n::t_count("panel.turn_progress",
                                 self.approx_tokens as u64,
                                 &[("elapsed", &elapsed),
                                   ("tokens", &format_tokens(self.approx_tokens))])
    }
}

/// "42s", "3m 5s", "4m", "1h 2m" - the CLI's units, without zero-padding and
/// without a zero minor unit (#396). The label is in a proportional font, so
/// padding never kept its width steady anyway.
fn format_elapsed(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    let (major, minor) = match (seconds / 3600, (seconds % 3600) / 60, seconds % 60) {
        (0, 0, s) => return format!("{s}s"),
        (0, m, s) => (format!("{m}m"), (s > 0).then(|| format!("{s}s"))),
        (h, m, _) => (format!("{h}h"), (m > 0).then(|| format!("{m}m"))),
    };
    match minor {
        Some(minor) => format!("{major} {minor}"),
        None => major,
    }
}

/// "950", "1.2k", "34k" - a token count at a glance.
fn format_tokens(tokens: usize) -> String {
    match tokens {
        0..1000 => tokens.to_string(),
        1000..10_000 => format!("{:.1}k", tokens as f64 / 1000.0),
        _ => format!("{}k", tokens / 1000),
    }
}

#[cfg(test)]
mod tests;
