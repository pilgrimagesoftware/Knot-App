//! One agent's MCP section, and the claim that keeps a probe from being
//! asked for twice.
//!
//! The section deliberately does *not* store "a probe is running". That is
//! read from the in-flight set, which a [`ProbeClaim`] leaves on drop, so an
//! unwind inside the task cannot strand the header on "checking" for the life
//! of the window. `agent_processes::SamplingClaim` learned that the hard way
//! (issue #376) and this is the same discipline applied per agent.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use knot_mcp_probe::{ConfigScope, Inventory, ProbeError, RemovalOutcome, ScopedRemoval};
use parking_lot::Mutex;
use uuid::Uuid;

use super::tools::{ToolsKey, ToolsState};

/// Agents with a probe in flight.
pub(crate) type InFlight = Arc<Mutex<BTreeSet<Uuid>>>;

/// Where a finished probe reports, and the main thread drains.
pub(crate) type ProbeResults = Arc<Mutex<Vec<ProbeReport>>>;

/// One finished probe, and the removals that ran before it and failed.
#[derive(Debug)]
pub(crate) struct ProbeReport {
    pub(crate) agent:           Uuid,
    pub(crate) outcome:         Result<Inventory, ProbeError>,
    /// Each scope whose removal failed (#549). Empty for a plain probe.
    pub(crate) removals_failed: Vec<(ConfigScope, ProbeError)>,
}

/// A claim on one agent's probe, released when it drops.
///
/// Also guarantees the section gets an *answer*: if the task unwinds without
/// reporting, the drop reports the failure itself. Without that the section
/// would sit with no rows, no error and no probe running - a state whose
/// header says "not checked yet" while nothing will ever check again.
pub(crate) struct ProbeClaim {
    agent:     Uuid,
    in_flight: InFlight,
    results:   ProbeResults,
    reported:  bool,
}

impl ProbeClaim {
    /// Claims this agent's probe, or `None` when one is already running.
    ///
    /// A request arriving while one is in flight is dropped rather than
    /// queued: the running probe's result answers both.
    pub(crate) fn claim(in_flight: &InFlight, results: &ProbeResults, agent: Uuid) -> Option<Self> {
        in_flight.lock().insert(agent).then(|| Self { agent,
                                                      in_flight: Arc::clone(in_flight),
                                                      results: Arc::clone(results),
                                                      reported: false })
    }

    /// Reports a removal and the probe that followed it, consuming the claim.
    pub(crate) fn report_removal(mut self, outcome: RemovalOutcome) {
        self.results
            .lock()
            .push(ProbeReport { agent:           self.agent,
                                outcome:         outcome.inventory,
                                removals_failed: outcome.failed, });
        self.reported = true;
    }
}

impl Drop for ProbeClaim {
    fn drop(&mut self) {
        if !self.reported {
            let unfinished = ProbeError::Io { program: String::new(),
                                              message: "the probe did not finish".to_owned(), };
            self.results
                .lock()
                .push(ProbeReport { agent:           self.agent,
                                    outcome:         Err(unfinished),
                                    removals_failed: Vec::new(), });
        }

        self.in_flight.lock().remove(&self.agent);
    }
}

/// Claims `agent`'s probe for `section`, handing back the claim and the
/// removal to run before it - or `None` when a probe is already running, in
/// which case the section yields to it
/// ([`McpSection::yield_to_running_probe`]): a plain request is answered by the
/// running probe, a removal waits.
///
/// The one way the window starts a probe, so the rule about a removal and a
/// running probe is the claim's, and its test drives the claim itself.
pub(crate) fn claim_probe(section: &mut McpSection, in_flight: &InFlight,
                          results: &ProbeResults, agent: Uuid)
                          -> Option<(ProbeClaim, Vec<ScopedRemoval>)> {
    let Some(claim) = ProbeClaim::claim(in_flight, results, agent)
    else {
        section.yield_to_running_probe();
        return None;
    };
    section.take_request();
    Some((claim, section.take_removal()))
}

/// One agent's MCP section.
#[derive(Debug, Default)]
pub(crate) struct McpSection {
    /// Whether the section is open. Does not gate probing: the collapsed
    /// header names what needs attention, so it needs an answer too.
    pub(crate) expanded: bool,
    /// A probe is wanted and has not been started.
    requested:           bool,
    /// Commands to run before that probe: a confirmed removal of a server
    /// from the agent's configuration (#549). Run in the probe's own task so
    /// its outcome lands the way a probe's does.
    removal:             Vec<ScopedRemoval>,
    /// The scopes the last removal failed in, and why - shown on Knot's row
    /// until the next removal is asked for.
    removals_failed:     Vec<(ConfigScope, String)>,
    /// A probe has been asked for at least once since this section appeared,
    /// so becoming visible again does not re-ask.
    ever_requested:      bool,
    /// The last inventory that landed. Kept across a later failure, so a
    /// probe that fails does not blank rows the user could still act on.
    inventory:           Option<Inventory>,
    /// The most recent failure, shown beside whatever rows survived it.
    failure:             Option<String>,
    /// Each row's tools, once asked for (#40). Cleared with a new inventory:
    /// a listing is only as current as the rows it was opened from.
    tools:               BTreeMap<ToolsKey, ToolsState>,
    /// Rows whose tools are open.
    open_tools:          BTreeSet<ToolsKey>,
}

impl McpSection {
    /// Opens or shuts the section, answering its new state.
    pub(crate) fn toggle(&mut self) -> bool {
        self.expanded = !self.expanded;
        self.expanded
    }

    /// Shuts the section, whatever state it was in.
    ///
    /// Opening the processes section beside it shuts this one: the two share
    /// a row while collapsed and an open one takes the full width, so both
    /// open at once has nowhere to go.
    pub(crate) fn collapse(&mut self) {
        self.expanded = false;
    }

    /// Asks for a probe: on first becoming visible, on refresh, and when a
    /// delegated terminal exits.
    pub(crate) fn request(&mut self) {
        self.requested = true;
    }

    /// Asks for `removal` to run, followed by a probe that shows its result.
    pub(crate) fn request_removal(&mut self, removal: Vec<ScopedRemoval>) {
        self.removal = removal;
        self.removals_failed.clear();
        self.requested = true;
    }

    /// Answers a request that found a probe already running.
    ///
    /// A plain request is dropped: the running probe's result answers it
    /// too. A removal is kept for the next tick, since the running probe does
    /// not perform it (#549) - dropping it would lose a change the user
    /// confirmed.
    pub(crate) fn yield_to_running_probe(&mut self) {
        if !self.has_removal() {
            self.take_request();
        }
    }

    /// Records which scopes the last removal failed in.
    pub(crate) fn set_removals_failed(&mut self, failed: Vec<(ConfigScope, ProbeError)>) {
        self.removals_failed = failed.into_iter()
                                     .map(|(scope, error)| (scope, error.to_string()))
                                     .collect();
    }

    /// The scopes the last removal failed in, and why.
    pub(crate) fn removals_failed(&self) -> &[(ConfigScope, String)] {
        &self.removals_failed
    }

    /// Forgets the failed scopes once the latest listing no longer holds a
    /// copy of the server at `knot_url`: the copy is gone - removed by hand,
    /// say - and "could not remove" would stay on Knot's row all session.
    pub(crate) fn forget_failures_without_copy(&mut self, knot_url: &str) {
        let copy_listed = self.inventory.as_ref().is_some_and(|inventory| {
                                                     inventory.rows().iter().any(|row| {
                                                         knot_mcp_probe::same_endpoint(row.target.full(),
                                                                                       knot_url)
                                                     })
                                                 });
        if !copy_listed {
            self.removals_failed.clear();
        }
    }

    /// Whether a removal is waiting. A probe already running does not answer
    /// one, so the request is kept for the next tick rather than dropped.
    pub(crate) fn has_removal(&self) -> bool {
        !self.removal.is_empty()
    }

    /// Takes the waiting removal, once the probe that runs it is certain to
    /// start.
    pub(crate) fn take_removal(&mut self) -> Vec<ScopedRemoval> {
        std::mem::take(&mut self.removal)
    }

    /// Whether this section has never asked for anything, and so should on
    /// becoming visible.
    pub(crate) fn needs_first_probe(&self) -> bool {
        !self.ever_requested && !self.requested
    }

    /// Whether a probe has been asked for and not yet started.
    ///
    /// Separate from [`Self::take_request`] so a caller can check before it
    /// has secured everything the probe needs. Taking the request first and
    /// then returning early loses it permanently - `ever_requested` is
    /// already set, so nothing asks again and the section sits on "not
    /// checked yet" while nothing will ever check.
    pub(crate) fn wants_probe(&self) -> bool {
        self.requested
    }

    /// Takes a pending request, if there is one.
    ///
    /// Call this only once the probe is certain to start, or once the
    /// request is deliberately being dropped.
    pub(crate) fn take_request(&mut self) -> bool {
        let requested = std::mem::take(&mut self.requested);
        self.ever_requested |= requested;

        requested
    }

    /// Records an outcome.
    ///
    /// A failure keeps the previous rows deliberately. They carry their own
    /// timestamp, so the section can show both "here is what I last knew" and
    /// "and here is why I could not check again" without pretending either is
    /// the other.
    pub(crate) fn publish(&mut self, outcome: Result<Inventory, ProbeError>) {
        match outcome {
            Ok(inventory) => {
                self.inventory = Some(inventory);
                self.failure = None;
                self.tools.clear();
                self.open_tools.clear();
            }
            Err(error) => self.failure = Some(error.to_string()),
        }
    }

    pub(crate) fn inventory(&self) -> Option<&Inventory> {
        self.inventory.as_ref()
    }

    pub(crate) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Opens or shuts `key`'s tools, answering whether they are now open.
    pub(crate) fn toggle_tools(&mut self, key: &ToolsKey) -> bool {
        if self.open_tools.remove(key) {
            return false;
        }
        self.open_tools.insert(key.clone());
        true
    }

    pub(crate) fn tools_open(&self, key: &ToolsKey) -> bool {
        self.open_tools.contains(key)
    }

    pub(crate) fn tools(&self, key: &ToolsKey) -> Option<&ToolsState> {
        self.tools.get(key)
    }

    pub(crate) fn set_tools(&mut self, key: ToolsKey, state: ToolsState) {
        self.tools.insert(key, state);
    }
}

#[cfg(test)]
mod tests;
