//! #549: a copy of Knot's own server in the agent's configuration is folded
//! into Knot's row, and the collapsed header and that row must agree about
//! it - the header once said "knot needs attention" while no row showed
//! anything wrong.

use std::collections::BTreeSet;

use knot_mcp_probe::{Inventory, ServerRow, ServerState, Target};

use super::super::rows::{KnotRow, SectionRow, compose};
use super::{SectionStatus, summary_text};

const KNOT_URL: &str = "http://127.0.0.1:8767/mcp";

static NONE_DISMISSED: BTreeSet<String> = BTreeSet::new();

fn running() -> knot_mcp::ServerState {
    knot_mcp::ServerState::Running { addr: "127.0.0.1:8767".parse().expect("an address"), }
}

/// The CLI's own `knot` entry, pointing at Knot's endpoint.
fn cli_knot(state: ServerState) -> ServerRow {
    ServerRow::new("knot", Target::Http { url: KNOT_URL.to_owned(), }, state)
}

fn github() -> ServerRow {
    ServerRow::new("github",
                   Target::Http { url: "https://github.example/mcp".to_owned(), },
                   ServerState::Connected)
}

fn collapsed(inventory: &Inventory, rows: &[SectionRow]) -> String {
    summary_text(&SectionStatus { is_running: true,
                                  expanded:   false,
                                  probing:    false,
                                  inventory:  Some(inventory),
                                  failure:    None,
                                  row_count:  rows.len(),
                                  dismissed:  &NONE_DISMISSED, })
}

fn knot(rows: &[SectionRow]) -> &KnotRow {
    match &rows[0] {
        SectionRow::Knot(knot) => knot,
        SectionRow::Agent(row) => panic!("expected Knot's row first, got {}", row.name),
    }
}

/// Every server some row shows asking for attention: the agent's own rows,
/// and the copies folded into Knot's.
fn shown_needing_attention(rows: &[SectionRow]) -> Vec<&str> {
    rows.iter()
        .flat_map(|row| -> Vec<&str> {
            match row {
                SectionRow::Knot(knot) => knot.copies_needing_attention()
                                              .map(|copy| copy.name.as_str())
                                              .collect(),
                SectionRow::Agent(server) if server.state.needs_attention() => {
                    vec![server.name.as_str()]
                }
                SectionRow::Agent(_) => Vec::new(),
            }
        })
        .collect()
}

/// The issue's case: the CLI's copy needs authentication. The header names
/// it, and Knot's row carries it as needing attention, with its state.
#[test]
fn a_failing_cli_copy_is_named_by_the_header_and_shown_on_knots_row() {
    let inventory = Inventory::probed(vec![cli_knot(ServerState::NeedsAuthentication), github()]);
    let rows = compose(running(), KNOT_URL, Some(&inventory), &NONE_DISMISSED);

    let header = collapsed(&inventory, &rows);

    assert_eq!(shown_needing_attention(&rows), ["knot"]);
    assert!(header.contains("knot"),
            "the header names the copy: {header}");
    let copy = knot(&rows).copies_needing_attention()
                          .next()
                          .expect("Knot's row shows the copy");
    assert_eq!(copy.state, ServerState::NeedsAuthentication);
    assert_eq!(rows.len(), 2, "the copy is folded in, not listed twice");
}

/// A copy that connects asks for nothing: the header has nothing to name and
/// Knot's row only notes that it is also configured.
#[test]
fn a_healthy_cli_copy_needs_no_attention_anywhere() {
    let inventory = Inventory::probed(vec![cli_knot(ServerState::Connected), github()]);
    let rows = compose(running(), KNOT_URL, Some(&inventory), &NONE_DISMISSED);

    let header = collapsed(&inventory, &rows);

    assert_eq!(shown_needing_attention(&rows), Vec::<&str>::new());
    assert!(knot(&rows).also_configured());
    assert!(!header.contains("knot"),
            "nothing needs attention: {header}");
    assert_eq!(header, knot_core::l10n::t("mcp.summary_all_connected"));
}
