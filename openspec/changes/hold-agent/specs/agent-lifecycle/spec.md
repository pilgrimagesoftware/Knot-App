# Spec Delta

## MODIFIED Requirements

### Requirement: Knot's own reset waits for open threads

A restart into a fresh conversation that the system starts by itself, such as
a plan step's `resetContext`, SHALL wait while the agent holds an unanswered
message, and SHALL go ahead once it no longer does. It SHALL also go ahead,
reopening the unanswered messages into the new conversation, once the agent
has been idle, and untouched by the user in its pane, for a grace period: an
idle agent is prompted by nothing, so a reply it has not sent by then never
comes, and its inbox nudge waits for the restart (#618). The grace SHALL count
from the later of the agent's last turn ending and the user's last activity
in its pane, so a user reading or answering the agent keeps it held. For an
agent with no turn ended since it was last restarted, it SHALL count from when
the task asking for the restart was sent instead of from a turn ending. An agent that is working or awaiting input SHALL stay held. A
restart the user asks for SHALL NOT wait.

Such a restart SHALL also wait while the agent is held (`agent-hold`), whatever
its state and however long it has been idle, and while its live session has a
turn in progress or a queued prompt from the user that it will still send
without the user acting. A prompt that failed, one queued behind it, one held
by a usage limit, and a session that ended or failed to connect SHALL NOT keep
it waiting. Prompts still queued SHALL stay queued through the restart.

#### Scenario: The reset waits for the reply

- **WHEN** a `resetContext` restart is due for an idle agent that holds an
  unanswered brief
- **THEN** it is not restarted until it has answered the brief's sender, or
  until it has been idle for the grace period

#### Scenario: An idle agent is not held forever

- **WHEN** an agent reads a brief, sends its sender nothing, and goes idle
  with a `resetContext` restart due
- **THEN** once it has been idle for the grace period it is restarted on a new
  conversation, with the brief back in its inbox

#### Scenario: An agent restarted with its conversation is not held forever

- **WHEN** an agent holding an unanswered brief is restarted keeping its
  conversation, and a `resetContext` task is dispatched to it before it has
  another turn
- **THEN** it is restarted on a new conversation once the grace period has
  passed since the dispatch

#### Scenario: The user in the pane keeps the hold

- **WHEN** the user types, clicks or scrolls in that idle agent's pane before
  the grace period runs out
- **THEN** it is not restarted until the grace period has passed again since
  that activity

#### Scenario: A working agent stays held

- **WHEN** an agent holding an unanswered brief is working or awaiting input
  when a `resetContext` restart is due
- **THEN** it is not restarted, however long the turn runs

#### Scenario: A completed task holds no later reset

- **WHEN** an agent finished its previous dispatched task with `complete-task`
  and no message, and a `resetContext` task is then dispatched to it
- **THEN** it is restarted on a new conversation as soon as it is idle

#### Scenario: The user's answer is not cut off

- **WHEN** a restart is due for a held agent and the user sends it a prompt
- **THEN** the prompt's turn runs to its end in the same conversation, and the
  restart happens after it

#### Scenario: The user's prompt waits behind a usage limit

- **WHEN** a restart is due for an agent that is not held, and the user's
  prompt is queued behind a usage limit or a failed prompt
- **THEN** the restart goes ahead, and the prompt is still queued after it
