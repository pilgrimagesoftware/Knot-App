# Proposal

## Why

While the user reads an agent's reply, a message from another agent can start
a new turn and scroll the reply away. After a few such turns the agent's
question has shrunk to "well, A or B?" (#589). Pinning (#526) helps the user
find the reply again, but does not stop the agent moving on. The user wants to
say "ignore your messages while I look at this; my answer goes first, then
pick up your work", from a button beside Copy, Reply and Pin.

## What Changes

- Every finished response's action bar gets a **Hold** button. It holds the
  agent, not the message, so it reads **Release** on every response while the
  agent is held.
- While an agent is held, Knot sends it no inbox nudge, and `check-messages`
  returns no unread message, only a notice telling it to end its turn.
  Messages stay unread and in order.
- The hold ends when the user releases it, or when a prompt the user sent is
  handed to the agent. That prompt goes first and the inbox after it.
- Nothing Knot does by itself replaces or answers a held conversation: a
  fresh-context restart waits, a scheduled start is skipped, the idle policy
  does not stop the agent, and Autopilot does not reply for the user. Another
  agent cannot close it.
- A held agent shows a "Held" line on its sidebar row and a strip above its
  composer with a Release button. `list-agents` reports `held`, so an
  orchestrator can tell a held agent from a stuck one.

## Decisions for Paul

Each has a recommendation; `design.md` has the reasoning.

1. **What a hold covers**: idle nudges only, or nudges and `check-messages`.
   Recommended: both. The spec delta is written that way.
2. **The strip above the composer**, in addition to the button. Recommended:
   yes. Without it, Release scrolls away with the response.
3. **Autopilot on a held agent**: drop its reply, or let it answer.
   Recommended: drop it.
4. **`close-agent` on a held agent**: refuse it, with a message saying the user
   is reading that agent and to try again after release, or let the creator
   close it. Recommended: refuse.

## Impact

- `knot-agents`: a runtime `held` flag on `Agent`, never saved.
- `knot-messaging`, `knot-mcp-tools`: `check-messages` withholding and notice;
  `close-agent` refuses a held target;
  `held` in `list-agents` and `describe-agents`.
- `knot-core`: a `Held` skip reason for scheduled starts; new `en.yml` keys.
- `knot`: the button, the strip, the sidebar line, and the checks in the
  nudge, restart, schedule, idle and Autopilot paths.
- Specs: ADDED `agent-hold`. MODIFIED `mcp-messaging`, `mcp-tools`,
  `agent-lifecycle`, `session-scheduling`.
- Docs: `docs/site/latest/agents.md`, `docs/site/latest/coordination.md`.
- No new dependency and no `unsafe`.

## Non-goals

- Stopping a turn that is already running. Stop does that.
- Refusing messages. A locked agent does that (#310); a held agent still
  receives them and reads them later.
- Keeping a hold across an app restart.
- A hold that expires by itself.
