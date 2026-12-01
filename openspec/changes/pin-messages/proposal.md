# Proposal

## Why

When agents are busy, a reply that needs the user's attention - an agent's
question, a message another agent sent in - scrolls out of view under the
traffic that follows it, and finding it again means scrolling back through the
whole conversation (#526).

## What Changes

- The user can pin a prompt or a response in an agent's conversation from its
  hover controls, and unpin it the same way. Incoming inter-agent messages are
  prompts in the conversation, so they pin like any other prompt.
- Pinned messages are listed in a compact strip at the top of that agent's
  panel, most recently pinned first: one line each saying whether it is a
  prompt or a response, when it was sent, and its first line. Three show; a
  "+N more" control expands the rest.
- Clicking a pinned item scrolls the conversation to the message, stops
  following new output, and briefly highlights the message. Each item has an
  unpin control.

## Impact

- `knot`: `panel_state` keeps the pins (by message index) and answers what the
  strip shows; `panel_view` draws the pin controls, the strip and the
  highlight; the workspace window's panel pane places the strip.
- Specs: ADDED `acp-panel-ui` "Pinning messages".
- Docs: `docs/site/latest/agents.md`.
- Not changed: tool-call cards, shell cards, notices and errors are not
  pinnable. They are not conversation text (find skips them for the same
  reason).
- Pins are kept for the life of the session and are **not** persisted across a
  restart. See `design.md`.
