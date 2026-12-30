# Design

Paul approved decisions 1 to 4 as recommended on 2026-12-29.

## Decision 1: what a hold covers

An idle agent runs no tools, so a held nudge is enough to keep it still. The
two options differ only when the agent is in a turn while held: the user
pressed Hold on an earlier response, or pressed it as a new turn began.

| | A: nudges only | B: nudges and `check-messages` (chosen) |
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

Neither option can take back a message the agent read before the hold.

## Where the state lives

`Agent::held: bool` in `AgentStore`, beside `fresh_context_requested`. It has
to be in the store, not the window: `check-messages` and `list-agents` run on
the MCP server's thread and see only the store. A store write also moves
`AgentStore::revision`, which the repaint poll already watches, so the sidebar
redraws without a new dirty flag.

Restart and deactivation clear it, as they clear `working_dir`. With the checks
below, only the user can cause either while the agent is held, so clearing it
there never overrides them. It is not in `SavedAgent`.

## The user's prompt goes first

The prompt queue is first in, first out, so a nudge already waiting in it
would go ahead of the user's answer. Holding therefore withdraws queued nudges
(`prompt_queue::drop_nudges`), and Autopilot replies with them (decision 3). A reply already being
steered into the turn is left, since the agent may have it; if the steer hands
it back, it is withdrawn then.

Holding also forgets which message the agent was last nudged about
(`nudged_messages`), whether or not a nudge was still queued. An agent nudged
about a message and then held may never see it: `check-messages` withholds it
from the very turn the nudge started. If the release sent nothing, that
message would wait until another arrived, although the hold notice promises a
prompt. If the agent did read it, nothing is unread and no nudge is due.

The hold ends when the user's prompt is **handed to the agent**, not when the
user presses Return. For an idle agent these are the same moment. For one in a
turn the prompt queues, and ending the hold at Return would let the running
turn read its inbox before the answer reached it. It also means a prompt
deleted or recalled from the queue leaves the agent held.

"Handed over" is one of three places: the direct send in
`deliver_panel_prompt_with`, the queue's `drain_panel_prompt`, and a steer that
was delivered. All three release through one function, for
`PromptOrigin::User` only. That origin covers the composer, the dashboard's
quick prompt, Send prompt to, a broadcast (for each agent it reaches), and
checklist and review submissions. A `!`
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
panel session has a turn active or a user prompt queued. Only a prompt the
queue will still send without the user doing more counts
(`prompt_queue::sends_a_user_prompt`): not a failed one, one behind a failed
one, or one a usage limit holds, and nothing in a session that ended or never
connected. Waiting on those could hold the task for good, which is #625 again.
The restart keeps the queue, so the user's prompt is not lost.

Once the answer's turn ends, the restart goes ahead and replaces the
conversation, as `resetContext` asks. A user who wants to read that reply too
can hold again. The strip says when a restart is waiting, so Release is not a
surprise.

`TASK_HELD_NOTICE` says "Knot will restart you", which is untrue during a
hold. A held agent gets the hold notice instead, and only that one:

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
  one. Classification still runs, so a reply that needs the user still marks
  the agent as awaiting input and still opens the dialog. **Yes, Continue** in
  that dialog is the user's own answer, so it releases the hold and is sent.
- **Startup and registration prompts**: a new conversation is never held. A
  restart ends the hold, and so does a connection that could not load the
  conversation (`AgentStore::record_opened_session`), before anything is sent.
  A resumed conversation stays held, and an adapter whose connection cannot
  register the agent (#552) still gets its one-line registration turn: without
  it the agent has no Knot tools. It is the one turn Knot starts during a hold.

## Ranking a held agent

`describe-agents` lists the cheapest agent able to start soonest first, and
`dispatch-task` takes the first of those for a task assigned by capability. A
held agent is Idle in the store but starts nothing until the user releases it,
so ranked as idle it would take tasks a free agent could do now. It ranks with
the working agents instead.

It is not skipped, as a locked agent is: messages to it are accepted. If it is
the only match, or the task names it, it gets the task, which waits for the
release.

## Decision 4: `close-agent` on a held agent

`close-agent` lets an agent remove one it created, and the conversation goes
with it. An orchestrator does this routinely when a builder reports finished,
which is also when the user is likely to be reading that builder's report.

It is refused. The result is `success: false`, the shape
`close-agent` already uses for a target the caller did not create, with a
message such as:

> Agent 'Builder 1' was not closed: the user is reading its conversation and
> has put it on hold. Try again after the user releases it.

The check goes after the ownership check, so a caller that may not close the
agent still gets that answer. The cost is that the caller has to try again;
`held` in `list-agents` tells it when. Closing it at release instead would
need a pending-close state, and would remove the agent just as the user's
answer reached it.

**Companions**: closing a creator removes its companions too, but a companion
cannot be held. Companions are shells on every path that creates one: MCP
`create-agent` rejects any other type, and the agent editor forces `shell`. A
shell has no conversation, so no Hold button. Closing a creator that is not
held therefore closes its companions as it does today. A held creator is
refused before anything is removed, so its companions stay too.

## Every path that ends or replaces a session

From the callers of the store's `remove`, `deactivate`, `deactivate_fresh`,
`restart` and `restart_keeping_conversation`, and of the window's
`teardown_session` and `restart_agents`, at 3da101d6.

Without the user:

| Path | While held |
|---|---|
| Fresh-context restart (`fresh_context.rs`) | Waits |
| Scheduled start (`scheduling.rs`) | Skipped |
| Idle deactivate or reset (`idle.rs`) | Does not happen |
| MCP `close-agent` (`agents/lifecycle.rs`) | Refused (decision 4) |
| A shell's process exits (`repaint.rs`) | Cannot apply: shells only |

An adapter that crashes or exits ends the session but not the agent. The
conversation stays on screen and the agent stays held.

By the user, and so not blocked: Restart and Restart All, Deactivate and
Deactivate All with their new-session variants, Remove and Close All, Bench,
Move to Workspace, an edit that restarts the agent, deleting the workspace,
and quitting. Each ends the hold. Closing the window does not: the agent stays
in the store, held, and its scheduled starts are still skipped. Opening it again
keeps the hold if the conversation resumes, and ends it if a new one starts,
since there is nothing left to read.

## Where the user sees and ends it

- **Button**: in `render_response_actions` after Pin, built like
  `pins::pin_button`. It is on every finished response, since the user may be
  reading an earlier one. Pressing Hold also stops following new output, as
  jumping to a pin does.
- **Strip above the composer** (decision 2, approved): "Held. Messages wait until you
  reply or release.", with the number waiting and a Release button. The
  button scrolls with its response, and on earlier responses shows only on
  hover. The strip is always in view and is a fixed keyboard stop.
- **Menus** (#708): Hold Agent and Release Agent beside Lock Agent, in the
  agent's context menu and the Agents menu. A response's button shows only
  while that response is the last message, so without these the keyboard
  could not hold an agent in a turn.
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
