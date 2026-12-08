//! Unit tests for [`super`]. The dialect is a contract with
//! `knot_mcp_tools::tasks::mermaid`, which writes it.

use super::*;

#[test]
fn a_plan_round_trips_from_the_emitted_dialect() {
    let graph = parse("flowchart LR\n    \
                       a[\"Research the API\"]:::done\n    \
                       b[\"Build it\"]:::pending\n    \
                       a --> b\n");

    assert_eq!(graph.nodes,
               vec![PlanNode { id:    "a".to_string(),
                               label: "Research the API".to_string(),
                               state: Some("done".to_string()), },
                    PlanNode { id:    "b".to_string(),
                               label: "Build it".to_string(),
                               state: Some("pending".to_string()), }]);
    assert_eq!(graph.edges, vec![(0, 1)]);
}

#[test]
fn a_node_without_a_state_class_parses() {
    let graph = parse("flowchart LR\n    a[\"just a box\"]\n");

    assert_eq!(graph.nodes[0].state, None);
}

/// An unknown class is kept rather than dropped, so a state added later
/// does not have to be taught to the parser before it can be drawn.
#[test]
fn an_unknown_state_class_is_kept_as_written() {
    let graph = parse("flowchart LR\n    a[\"x\"]:::retrying\n");

    assert_eq!(graph.nodes[0].state.as_deref(), Some("retrying"));
}

/// An edge may be declared before the node it points at, as it is when a
/// plan lists every node first.
#[test]
fn an_edge_declared_before_its_target_still_connects() {
    let graph = parse("flowchart LR\n    a --> b\n    a[\"x\"]\n    b[\"y\"]\n");

    assert_eq!(graph.edges, vec![(0, 1)]);
}

#[test]
fn an_edge_naming_an_unknown_node_is_dropped() {
    let graph = parse("flowchart LR\n    a[\"x\"]\n    a --> ghost\n");

    assert!(graph.edges.is_empty());
}

#[test]
fn a_duplicate_edge_is_recorded_once() {
    let graph = parse("flowchart LR\n    a[\"x\"]\n    b[\"y\"]\n    a --> b\n    a --> b\n");

    assert_eq!(graph.edges, vec![(0, 1)]);
}

#[test]
fn a_self_edge_is_dropped() {
    let graph = parse("flowchart LR\n    a[\"x\"]\n    a --> a\n");

    assert!(graph.edges.is_empty());
}

/// Anything it does not understand is skipped, not fatal: a diagram from
/// some other agent's view-mermaid call should draw as far as it is
/// understood.
#[test]
fn unrecognised_lines_are_ignored_rather_than_fatal() {
    let graph = parse("graph TD\n\
                       %% a comment\n    \
                       subgraph cluster\n    \
                       a[\"x\"]\n    \
                       end\n    \
                       classDef done fill:#0f0\n");

    assert_eq!(graph.nodes.len(), 1);
    assert_eq!(graph.nodes[0].label, "x");
}

#[test]
fn an_empty_or_unparseable_document_is_an_empty_graph() {
    assert!(parse("").is_empty());
    assert!(parse("flowchart LR\n").is_empty());
    assert!(parse("not mermaid at all").is_empty());
}

/// Mermaid shapes other than `["..."]` are not part of the dialect, and a
/// node id is an identifier - neither should be half-read.
#[test]
fn a_shape_outside_the_dialect_is_not_mistaken_for_a_node() {
    assert!(parse("flowchart LR\n    a(rounded)\n").is_empty());
    assert!(parse("flowchart LR\n    a b[\"spaced id\"]\n").is_empty());
}

fn nodes(count: usize) -> String {
    use std::fmt::Write as _;
    (0..count).fold(String::new(), |mut out, index| {
                  writeln!(out, "    n{index}[\"task {index}\"]").expect("writing to a String");
                  out
              })
}

/// At each limit the diagram parses; one past it, it is marked too large and
/// nothing of it is kept.
#[test]
fn a_diagram_past_a_limit_is_too_large() {
    use knot_core::consts::{MERMAID_MAX_EDGES, MERMAID_MAX_NODES, MERMAID_MAX_SOURCE_BYTES};

    let at_nodes = parse(&format!("flowchart LR\n{}", nodes(MERMAID_MAX_NODES)));
    assert!(!at_nodes.too_large);
    assert_eq!(at_nodes.nodes.len(), MERMAID_MAX_NODES);

    let past_nodes = parse(&format!("flowchart LR\n{}", nodes(MERMAID_MAX_NODES + 1)));
    assert!(past_nodes.too_large);
    assert_eq!(past_nodes.nodes.len(), 0);

    let edges: String = (0..=MERMAID_MAX_EDGES).map(|_| "    n0 --> n1\n").collect();
    let past_edges = parse(&format!("flowchart LR\n{}{edges}", nodes(2)));
    assert!(past_edges.too_large);

    let past_bytes = parse(&format!("flowchart LR\n%%{}\n", "x".repeat(MERMAID_MAX_SOURCE_BYTES)));
    assert!(past_bytes.too_large);
}

/// An edge names the first node declared under its id, as the list scan the
/// map replaced did.
#[test]
fn an_edge_resolves_to_the_first_node_with_its_id() {
    let graph =
        parse("flowchart LR\n    a[\"first\"]\n    b[\"b\"]\n    a[\"again\"]\n    a --> b\n");

    assert_eq!(graph.edges, [(0, 1)]);
}

/// A cyclic diagram at the node limit still lays out: depths settle within
/// the node count, so the pass count is bounded.
#[test]
fn a_cycle_at_the_limit_lays_out() {
    use knot_core::consts::MERMAID_MAX_NODES;

    let count = MERMAID_MAX_NODES;
    let ring = {
        use std::fmt::Write as _;
        (0..count).fold(String::new(), |mut out, index| {
                      writeln!(out, "    n{index} --> n{}", (index + 1) % count)
                          .expect("writing to a String");
                      out
                  })
    };
    let graph = parse(&format!("flowchart LR\n{}{ring}", nodes(count)));
    assert!(!graph.too_large);

    let laid = crate::plan_view::layout::layout(&graph);

    assert_eq!(laid.cards.len(), count);
    assert!(laid.cards.iter().all(|card| card.depth <= count));
}
