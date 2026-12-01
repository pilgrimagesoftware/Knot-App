# Design

## A pin is a message index

`PanelState::messages` only ever grows (`push_message` is the one way in), so a
message's index is stable for the life of the session. A pin is that index; the
strip reads the message's text when it draws, so a reply still streaming when
it was pinned shows its latest first line.

## Pins are per session, not persisted

The brief allowed persisting pins if the conversation store could carry them
cleanly. It cannot, today:

- Knot does not store conversations. A restored session's history is the
  agent's replay of it, matched back to Knot's records only where an entry
  can be recognised (`panel_state::times`). Notices, errors and shell cards are
  never replayed, and a prompt the agent's harness injected may replay
  differently or not at all.
- That matching runs at the first live prompt (`EntryTimes::go_live`), because
  nothing tells the panel state when a replay has finished. Persisted pins
  would stay missing from a restored conversation until the user sent
  something.

A pin that silently disappears or arrives late is worse than one that clearly
lasts for the session. Persisting pins belongs with a signal for "replay
finished", which would also let entry times reconcile without waiting for a
prompt.

## The strip's order and cap

Most recently pinned first: what the user has just pinned is what they want in
reach. Three rows show; "+N more" expands the list in place, capped in height
with its own scrollbar (`capped_scroll`), so a long list cannot push the
conversation off the pane. Whether it is expanded is the pane's, kept on its
`PanelList` beside the find highlight, not in a new per-agent map on the
window.

## Highlighting

Clicking a pin records the message and the moment on the pane's `PanelList`.
The row draws an accent background that fades out over
`PIN_FLASH_DURATION`, animated by GPUI so it repaints itself while it runs.
The row checks the elapsed time as it draws, so scrolling the row away and
back after the flash has finished does not start it again.
