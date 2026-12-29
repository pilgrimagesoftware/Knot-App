# Design

## Decision 1: what a hold covers

An idle agent runs no tools, so a held nudge is enough to keep it still. The
two options differ only when the agent is in a turn while held: the user
pressed Hold on an earlier response, or pressed it as a new turn began.

| | A: nudges only | B: nudges and `check-messages` (recommended) |
|---|---|---|
| User | A running turn can still read new messages and carry on, so the reply scrolls away | A running turn gets no new messages and is told to end |
| Agent | Its inbox works as usual during a turn | An empty list and a notice: end your turn, you will be prompted later |
| Sender | The message may be read during the hold | The message is not read until release |
| Both | `send-message` succeeds; `list-agents` shows `held` | The same |
| Cost | Window code only, plus the reworded restart notice | Also a wider withhold option in `knot-messaging` and one more notice |

**B**, because the issue asks for "ignore your messages while I'm looking at
this", and A breaks that in the case where the conversation is moving. #701
already built the mechanism: `CheckOptions::withhold` and a `notice`.

What B costs: an urgent message, such as "stop, wrong branch", does not reach
an agent that is working while held. The user is looking at that agent and can
stop it.

Choosing A removes the `check-messages` requirement from `agent-hold`, the
`mcp-messaging` "Check and mark-read" change, and task 2.1. The reworded
restart notice (task 2.2) stays.

Neither option can take back a message the agent read before the hold.

## Where the state lives

`Agent::held: bool` in `AgentStore`, beside `fresh_context_requested`. It has
to be in the store, not the window: `check-messages` and `list-agents` run on
the MCP server's thread and see only the store. A store write also moves
`AgentStore::revision`, which the repaint poll already watches, so the sidebar
redraws without a new dirty flag.

Restart and deactivation clear it, as they clear `working_dir`. Only the user
can cause either while the agent is held (see below), so clearing it there
never overrides them. It is not in `SavedAgent`.

## The user's prompt goes first

The prompt queue is first in, first out, so a nudge already waiting in it
would go ahead of the user's answer. Holding therefore withdraws queued nudges
(`prompt_queue::drop_nudges`) and forgets that they were sent
(`nudged_messages`), so the poll nudges once after release. A nudge the agent
already received is not forgotten: it had its one nudge.

The hold ends when the user's prompt is **handed to the agent**, not when the
user presses Return. For an idle agent these are the same moment. For one in a
turn the prompt queues, and ending the hold at Return would let the running
turn read its inbox before the answer reached it. It also means a prompt
deleted or recalled from the queue leaves the agent held.

"Handed over" is one of three places: the direct send in
`deliver_panel_prompt_with`, the queue's `drain_panel_prompt`, and a steer that
was delivered. All three release through one function, for
`PromptOrigin::User` only. That origin covers the composer, the dashboard's
quick prompt, Send prompt to, and checklist and review submissions. A `!`
command, a permission answer and a question card's answer are not prompts and
do not release.

After release, a nudge cannot overtake the prompt: `push_prompt` sets
`turn_active` in the same call, so a nudge sent on the next tick queues.

## A pending fresh-context restart

`restart_for_fresh_context` skips a held agent, whatever its state, including
Error and an expired reply grace. The request stays on the agent, the task
stays unread, and the restart happens after release, so nothing is lost.

Release by prompt needs one more check. `ready_for_fresh_context` reads the
agent's state from the store, and the activity tracker writes that a moment
after the prompt is sent. A tick in between sees an idle agent and would
restart it over the user's answer. The restart therefore also waits while the
panel session has a turn active or a user prompt queued. A failed queued
prompt does not count, or it would hold the restart until someone noticed it.

Once the answer's turn ends, the restart goes ahead and replaces the
conversation, as `resetContext` asks. A user who wants to read that reply too
can hold again. The strip says when a restart is waiting, so Release is not a
surprise.

`TASK_HELD_NOTICE` says "Knot will restart you", which is untrue during a
hold. A held agent gets the hold notice instead, and only that one. Draft:

> The user is reading this conversation and has put you on hold. New messages
> are not listed here. End your turn now. Knot will prompt you to check your
> inbox after the user replies or releases you. Checking again will not show
> them.

It appears whether or not messages are waiting, so an agent expecting a reply
does not poll for it.

## Other things that would move a held conversation

The brief names the restart and the scheduled start. Reading the code turned
up two more.

- **Scheduled start**: `scheduled_run_blocker` answers a new
  `SkipReason::Held`, so the run is skipped and the row says why.
- **Idle policy**: `idle_busy` asks the same function, so a held agent counts
  as busy and is neither deactivated nor reset. Without this, a 30-minute idle
  reset would wipe a reply the user held and walked away from.
- **Autopilot** (decision 3): a reply it wrote for the user is dropped while
  the agent is held, and the conversation notes that. Queueing it is worse: it
  would arrive after the user's own answer, as a second and possibly opposite
  one. Classification still runs, so the agent is still marked as awaiting
  input.
- **Startup prompt**: goes only to a new session, which is never held.

## Where the user sees and ends it

- **Button**: in `render_response_actions` after Pin, built like
  `pins::pin_button`. It is on every finished response, since the user may be
  reading an earlier one. Pressing Hold also stops following new output, as
  jumping to a pin does.
- **Strip above the composer** (decision 2): "Held. Messages wait until you
  reply or release.", with the number waiting and a Release button. The
  button scrolls with its response, and on earlier responses shows only on
  hover. The strip is always in view and is a fixed keyboard stop.
- **Sidebar**: a "Held" detail line with its own icon, as Locked has, and the
  same text in the compact sidebar's tooltip.
- **Keyboard**: both are ordinary buttons, reached with Tab and pressed with
  Space or Return. No new global shortcut; one can be added to `Shortcut`
  later if it is wanted.

## A forgotten hold

Nothing expires a hold, so a forgotten one stops that agent's messages, its
dispatched tasks and its scheduled starts. A timeout would bring back the
problem the user is solving, at a moment they did not choose. Visibility is
the answer: the sidebar line for the user, and `held` in `list-agents` for an
orchestrator wondering why a dispatched agent sits idle.
