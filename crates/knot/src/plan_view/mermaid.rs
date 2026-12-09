//! Reading back the Mermaid flowchart subset the task tools emit.
//!
//! The panel is handed a string, not a graph - `Agent::mermaid_source` is
//! the surface `view-mermaid` already writes to, and reusing it is what
//! lets any agent's diagram render, not just an orchestrator's plan. So the
//! structure has to be recovered from the text.
//!
//! Deliberately partial and total: it understands the dialect
//! `knot_mcp_tools`'s plan renderer emits (see its `tasks::mermaid`), and
//! ignores every line it does not, rather than failing. A diagram from some
//! other agent's `view-mermaid` call is then drawn as far as it is
//! understood instead of showing nothing.
//!
//! Bounded: a source over `MERMAID_MAX_SOURCE_BYTES`, or one declaring more
//! than `MERMAID_MAX_NODES` nodes or `MERMAID_MAX_EDGES` edges, parses to an
//! empty graph marked [`PlanGraph::too_large`], which the pane says in words.
//! Every card is laid out and drawn on the UI thread, so an unbounded
//! diagram would hold the window for as long as the pane is open.

use std::collections::{HashMap, HashSet};

use knot_core::consts::{MERMAID_MAX_EDGES, MERMAID_MAX_NODES, MERMAID_MAX_SOURCE_BYTES};

/// A node's state class, if it carried one. Unknown classes are kept as
/// written: the renderer colours the ones it knows and leaves the rest
/// neutral, so a future state does not have to be taught here first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanNode {
    pub id:    String,
    pub label: String,
    pub state: Option<String>,
}

/// A parsed diagram: nodes in declaration order, edges as index pairs into
/// them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanGraph {
    pub nodes:     Vec<PlanNode>,
    pub edges:     Vec<(usize, usize)>,
    /// The source was over one of the limits; nothing of it is kept.
    pub too_large: bool,
}

impl PlanGraph {
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn too_large() -> Self {
        Self { too_large: true,
               ..Self::default() }
    }
}

/// Parses a node line: `id["label"]` with an optional `:::state`.
fn parse_node(line: &str) -> Option<PlanNode> {
    let (id, rest) = line.split_once("[\"")?;
    let id = id.trim();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let (label, rest) = rest.split_once("\"]")?;
    let state = rest.trim()
                    .strip_prefix(":::")
                    .map(str::trim)
                    .filter(|state| !state.is_empty())
                    .map(str::to_string);
    Some(PlanNode { id: id.to_string(),
                    label: label.to_string(),
                    state })
}

/// Parses an edge line: `from --> to`.
fn parse_edge(line: &str) -> Option<(String, String)> {
    let (from, to) = line.split_once("-->")?;
    let (from, to) = (from.trim(), to.trim());
    if from.is_empty() || to.is_empty() {
        return None;
    }
    Some((from.to_string(), to.to_string()))
}

/// Recovers what it can from `source`. Never fails; an unrecognised
/// document yields an empty graph, which the caller shows as "nothing to
/// draw" rather than as an error.
pub fn parse(source: &str) -> PlanGraph {
    if source.len() > MERMAID_MAX_SOURCE_BYTES {
        return PlanGraph::too_large();
    }
    let mut graph = PlanGraph::default();
    let mut edges: Vec<(String, String)> = Vec::new();

    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        // Edges first: a node line cannot contain `-->`, but an edge line
        // could otherwise be mistaken for a malformed node.
        if let Some(edge) = parse_edge(line) {
            edges.push(edge);
        }
        else if let Some(node) = parse_node(line) {
            graph.nodes.push(node);
        }
        if graph.nodes.len() > MERMAID_MAX_NODES || edges.len() > MERMAID_MAX_EDGES {
            return PlanGraph::too_large();
        }
    }
    // Resolved after every node is known, so an edge declared before its
    // target still connects. Looked up by id and de-duplicated through sets,
    // not by scanning the lists per edge.
    // The first node declared under an id is the one an edge names, as the
    // list scan this replaced found it.
    let mut index: HashMap<&str, usize> = HashMap::with_capacity(graph.nodes.len());
    for (position, node) in graph.nodes.iter().enumerate() {
        index.entry(node.id.as_str()).or_insert(position);
    }
    let mut seen = HashSet::new();
    let mut resolved = Vec::new();
    for (from, to) in &edges {
        if let (Some(&from), Some(&to)) = (index.get(from.as_str()), index.get(to.as_str()))
           && from != to
           && seen.insert((from, to))
        {
            resolved.push((from, to));
        }
    }
    graph.edges = resolved;
    graph
}

#[cfg(test)]
mod tests;
