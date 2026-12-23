# Proposal

## Why

When a session that ran out of context is resumed, the summary Claude Code
wrote at compaction shows up in the conversation as a user prompt bubble
(issue #610). It can run to pages, it retells what the user already knows,
and it isn't something the user said.

Claude Code persists the summary as a `type: "user"` message with
`isCompactSummary: true`, opening with "This session is being continued from a
previous conversation". `claude-agent-acp` replays it as a `compaction_update`
only to clients that advertise the `session.compaction` capability. Knot
doesn't advertise it, so the summary arrives as an ordinary
`user_message_chunk`, with no origin tag.

## What Changes

- The panel's replayed-chunk classifier recognises a compaction summary: a
  chunk that isn't tagged as the user's (`human`/`channel` origin) and whose
  text opens with Claude Code's continuation preamble. This is the same prefix
  the adapter recognises it by.
- The summary becomes its own entry, `PanelMessage::ContextSummary`, holding
  the summary without the framing written for the model: the preamble line, a
  leading `<system-reminder>`, the `Summary:` label and the closing
  instructions. If the framing isn't recognised, the whole text is kept.
- It draws collapsed, as one line, "Earlier conversation summarized". A
  disclosure button opens it to the text and closes it again. The button is a
  tab stop, and Enter or Space toggles it.
- Opened summaries are stored by message index, the same way pins are.
- Find searches summaries, collapsed ones too, and opens one when its match
  becomes current (#663). The opened summary is drawn as Markdown, can be
  selected like a reply, and has a copy control like a prompt.

Advertising `session.compaction` and rendering `compaction_update` is a larger
change (live compaction progress as well as replay). It is out of scope.

## Impact

- `knot`: `panel_state::harness`, the `fold` path for user chunks,
  `panel_state::context_summary`, `panel_view::context_summary`, the pane's
  callback wiring.
- `knot-core`: `panel.context_summary.*` localization keys.
- Specs: `acp-panel-ui`.
