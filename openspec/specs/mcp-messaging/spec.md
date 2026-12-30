# mcp-messaging Specification

## Purpose
Defines the in-process agent-to-agent message queue: send, broadcast, check,
unread tracking, the workspace and companion routing rules that constrain who
may message whom, the idle-time delivery nudge, and retention cleanup. Messages
are runtime state; the intended Rust behavior matches the Swift reference,
including that messages do not survive an app restart.

## Requirements

### Requirement: Message model

A message SHALL carry a unique id, sender id, recipient id (both stored as
agent uuids), content, a timestamp, a read flag defaulting to false, the time
it was read (none while unread), and its kind: direct, one copy of a
broadcast, a dispatched task's goal, or a notice Knot wrote on an agent's
behalf.
Messages SHALL be held in memory only and SHALL NOT persist across app
restarts.

#### Scenario: New message is unread

- **WHEN** a message is created
- **THEN** its read flag is false and it has a fresh id and timestamp

#### Scenario: Reading stamps the time

- **WHEN** a recipient checks its messages and they are marked read
- **THEN** each of them records when it was read

### Requirement: Sender must be registered

Send and broadcast SHALL be rejected unless the sender resolves to a known
agent that is registered with MCP. Rejection SHALL return an explanatory
string, the same for both: broadcast SHALL be rejected with the error a send
gets, not answered with a recipient count of zero.

#### Scenario: Unregistered sender

- **WHEN** an unregistered agent calls send-message
- **THEN** no message is stored and the caller receives "Sender not registered"

#### Scenario: Unregistered sender broadcasts

- **WHEN** an unregistered agent calls broadcast-message
- **THEN** no message is stored and the caller receives "Sender not registered"

### Requirement: Recipients are workspace-scoped

A message SHALL be delivered only to a recipient in the same workspace as the
sender. A recipient outside the sender's workspace SHALL be treated as not
found.

#### Scenario: Cross-workspace send fails

- **WHEN** the sender targets an agent in another workspace
- **THEN** the result is "Recipient not found" and nothing is stored

### Requirement: Shell agents cannot receive messages

Send and broadcast SHALL skip shell agents. A direct send to a shell agent
SHALL return "Cannot send messages to shell agents".

#### Scenario: Direct send to shell agent

- **WHEN** an agent sends to a shell agent
- **THEN** the send is rejected with the shell-agent message

### Requirement: Companion routing rules

A companion agent SHALL only send to, and only receive from, its owner. A
non-owner sending to a companion SHALL be rejected with "Only the owner can
send messages to a companion agent"; a companion sending to anyone other than
its owner SHALL be rejected with "Companion agents can only send messages to
their owner". Broadcast SHALL apply the same filter per recipient.

#### Scenario: Owner messages its companion

- **WHEN** owner `A` sends to companion `C` where `C.created_by == A`
- **THEN** the message is stored

#### Scenario: Third party messages a companion

- **WHEN** agent `B` (not the owner) sends to companion `C`
- **THEN** the send is rejected

### Requirement: Idle-time delivery nudge

When a message is stored (whether from a direct send or a broadcast) and the
recipient is currently Idle, the system SHALL deliver a short "check your
inbox" prompt to the recipient over whichever channel drives it: a prompt in
its session for an agent running over ACP. When the recipient is not Idle,
the message waits in the queue and is surfaced on the recipient's next
transition to Idle.

The nudge SHALL be subject to a guard that prevents it landing on an agent
that is mid-conversation: it SHALL NOT be delivered while the recipient has a
turn in flight or a permission request outstanding, since a prompt sent then
is either rejected or jumps the queue ahead of the work the agent is already
doing.

A recipient SHALL be nudged at most once per message. A message that has
already produced a nudge SHALL NOT produce another while it stays unread, so
an agent that leaves its inbox unread is not prompted on every idle moment. A
hold is the exception: `check-messages` withholds messages during one, so one
still unread when it ends SHALL be nudged about once more.

Divergence from the Swift reference: the Swift app idle-gates the nudge for
direct sends but nudges every broadcast recipient unconditionally. The Rust
port SHALL idle-gate both paths identically.

A recipient with no live session gets one this way only when a direct send
activated it (see "Direct send activates a deactivated recipient"); the nudge
itself SHALL NOT start a session. Activation and the nudge are separate
effects of the same send - activation makes the recipient's session exist,
the nudge (subject to its own idle/turn-in-flight guard, evaluated against
the recipient's state after activation) is what tells it a message is
waiting.

A held agent SHALL NOT be nudged until its hold ends; see `agent-hold`.

#### Scenario: Recipient idle at send time

- **WHEN** a message arrives for an Idle recipient with the guard inactive
- **THEN** the inbox prompt is delivered to that recipient

#### Scenario: Recipient busy at send time

- **WHEN** a message arrives for a Working recipient
- **THEN** nothing is delivered and the message stays unread until the
  recipient is Idle

#### Scenario: Broadcast to a busy recipient

- **WHEN** a broadcast reaches an eligible recipient that is currently Working
- **THEN** the message is stored unread and no prompt is delivered until that
  recipient next becomes Idle

#### Scenario: Recipient mid-turn is not interrupted

- **WHEN** a message arrives for a recipient whose session has a turn in
  flight or a permission request outstanding
- **THEN** no prompt is delivered, and it is delivered once that turn ends

#### Scenario: An unread message nudges once, not repeatedly

- **WHEN** a recipient is nudged about a message and leaves it unread while
  going idle again
- **THEN** no further prompt is delivered for that message

#### Scenario: A hold kept the message from the nudged turn

- **WHEN** a recipient is nudged, the user holds it before it reads the
  message, and then releases it
- **THEN** it is nudged about that message once more when it is next Idle

#### Scenario: Recipient with no live session

- **WHEN** a message arrives for an agent whose session is not running
- **THEN** nothing is delivered, the message stays unread, and it is
  delivered when that agent next has a live session and is idle

#### Scenario: Broadcast recipient with no live session stays queued

- **WHEN** a broadcast reaches an eligible recipient whose session is not
  running
- **THEN** nothing is delivered, the message stays unread, no activation is
  triggered, and it is delivered when that agent next has a live session and
  is idle

#### Scenario: Recipient is held

- **WHEN** a message arrives for an Idle recipient the user is holding
- **THEN** nothing is delivered until the hold ends

### Requirement: Direct send activates a deactivated recipient

A direct `send` whose recipient resolves to a deactivated agent SHALL
activate that agent - starting its session the same way selecting it in the
UI does - as part of delivering the message. Activation SHALL happen only
after the existing workspace, shell-agent, and companion routing checks
pass; a send rejected by any of those SHALL NOT activate anyone.

`broadcast` SHALL NOT activate any recipient: it addresses every eligible
member of the workspace rather than one agent the sender specifically chose,
so a deactivated agent stays stopped until a direct send targets it or a
person selects it.

#### Scenario: Direct send to a deactivated recipient starts it

- **WHEN** a registered agent sends directly to a deactivated agent in its
  workspace
- **THEN** the message is stored and the recipient's session starts

#### Scenario: A rejected send does not activate anyone

- **WHEN** a direct send to a deactivated agent is rejected by a routing rule
  (cross-workspace, shell agent, or companion violation)
- **THEN** the recipient stays deactivated

#### Scenario: Broadcast never activates a deactivated recipient

- **WHEN** a broadcast reaches a deactivated agent in the sender's workspace
- **THEN** the message is stored unread and the recipient stays deactivated

### Requirement: Check and mark-read

Check-messages SHALL return the caller's unread messages and, by default, mark
them read. A caller MAY request a non-destructive read that leaves the flags
unchanged, MAY ask for messages already read as well, and MAY limit the
result to messages sent at or after a given time. A check SHALL mark read
only the unread messages it returned. A task waiting for its assignee's fresh
conversation is held back from every check until then; see `mcp-tools`' "A task
may start its assignee on a fresh conversation". Unread queries SHALL report whether any
unread message exists and SHALL be able to return the most recent unread
message id.

Unread messages are held back from a held agent's checks until its hold ends;
see `agent-hold`.

#### Scenario: Check clears unread

- **WHEN** an agent checks messages with default options
- **THEN** it receives its unread messages and a subsequent unread query
  reports none

#### Scenario: A message left out is left unread

- **WHEN** an agent checks with a `since` later than an unread message was
  sent
- **THEN** that message is not returned and is still unread

#### Scenario: A held agent checks

- **WHEN** a held agent checks messages with default options
- **THEN** it receives no unread message, and all of them stay unread

### Requirement: Broadcast fan-out

Broadcast SHALL create one message per eligible recipient in the sender's
workspace (excluding the sender, unregistered agents, shell agents, locked
agents, and companion-rule violations). Each stored message SHALL follow the
same idle-gated delivery nudge as a direct send (see "Idle-time delivery
nudge"). The return value SHALL be the number of messages created. A sender
that may not send at all - unregistered, or locked - SHALL be rejected with the
same error a direct send from it gets, rather than reported as a broadcast that
reached no one.

#### Scenario: Broadcast to a mixed workspace

- **WHEN** a registered agent broadcasts in a workspace with two other
  registered non-shell agents and one shell agent
- **THEN** two messages are created and the count is 2

### Requirement: Retention cleanup

The system SHALL cap stored read messages, discarding the oldest read messages
beyond a fixed retention (100). Unread messages SHALL never be discarded by
cleanup.

#### Scenario: Old read messages pruned

- **WHEN** more than 100 read messages accumulate
- **THEN** the oldest read messages are removed down to 100 and no unread
  message is touched

### Requirement: Inbox nudges preserve interrupted session work

An automatic inbox nudge SHALL be queued behind the agent's active session and
SHALL NOT interrupt, replace, discard, or permanently suspend the currently
pending task. The nudge text SHALL tell the agent to check its inbox and, if
there is nothing to do, continue its previous work. After the nudge is
acknowledged or handled, the agent session SHALL continue the pending task
from its prior state.

A queued nudge SHALL be withdrawn once its agent has no unread message left -
the agent read its inbox itself while the nudge waited - so the queue above the
composer does not show a "check your inbox" for messages already picked up. A
later unread message SHALL be nudged afresh.

#### Scenario: Nudge arrives while a task is paused

- **WHEN** an agent has pending work and receives an automatic "check your
  inbox" nudge
- **THEN** the nudge waits behind the pending work, and its text tells the
  agent to continue the previous work if there is nothing to do

#### Scenario: The inbox is read while the nudge waits

- **WHEN** a nudge is queued behind an agent's turn and the agent reads its
  inbox during that turn
- **THEN** the nudge leaves the queue without being sent, and any prompts
  queued around it keep their order

#### Scenario: Nudge interrupts delivery of a task update

- **WHEN** an inbox nudge arrives while the agent session is delivering an
  update for its current task
- **THEN** the nudge is queued without interrupting the update, and the update
  state and current task resume afterward

#### Scenario: Ordinary user message remains independent

- **WHEN** a user sends a normal message rather than an automatic inbox nudge
- **THEN** the existing prompt and queue rules apply without continuation
  semantics being inferred

### Requirement: Locked agents cannot be messaged

An agent MAY be locked. A send to a locked agent SHALL be rejected with
"Recipient is locked and cannot receive messages", SHALL store nothing, and
SHALL NOT activate the recipient. Broadcast SHALL skip locked recipients.

#### Scenario: Message to a locked agent

- **WHEN** an agent sends a message to a locked, deactivated agent
- **THEN** the send is rejected, nothing is stored, and the recipient is not
  started

### Requirement: Locked agents cannot send messages

A send from a locked agent SHALL be rejected with "Locked agents cannot send
messages", and so SHALL a broadcast from one, creating no messages.

#### Scenario: Locked agent sends

- **WHEN** a locked agent calls send-message
- **THEN** the send is rejected and nothing is stored

#### Scenario: Locked agent broadcasts

- **WHEN** a locked agent calls broadcast-message
- **THEN** the call is an error saying locked agents cannot send messages, and
  nothing is stored

### Requirement: Locked agents are passed over for tasks and reported

`dispatch-task` SHALL NOT choose a locked agent for a capability-matched task,
and SHALL be rejected when the named assignee is locked. `list-agents` and
`describe-agents` SHALL report whether each agent is locked.

#### Scenario: Capability dispatch passes over a locked agent

- **WHEN** a task's capabilities match a locked agent and an unlocked one
- **THEN** the unlocked agent is assigned the task

### Requirement: A read message is owed a reply

A message SHALL be unanswered when its recipient has read it, it was sent
directly by another agent that still exists, it is not a broadcast, a
dispatched task's goal or a notice, and the recipient has sent no message
other than a notice to its sender since it was sent. Any such message SHALL
settle every message from that sender sent before it, including one the
recipient had not read yet: a reply is not matched to the message it answers.

An unanswered message holds its recipient back from a fresh-context restart, a
scheduled run and an idle stop. What a restart into a new conversation reopens
SHALL be decided by a second, wider rule: the same messages, but counting only
replies sent since the recipient read them. A reply sent before the read may
have crossed with the message rather than answered it, so the message SHALL be
reopened though it holds nothing back, but only once: an agent with nothing to
add writes to nobody, and would get it back on every reset. A message with no
reply since it was sent SHALL be reopened on every such restart.

#### Scenario: A reply settles the brief

- **WHEN** an agent reads a brief and then sends its sender a message
- **THEN** the brief is no longer unanswered

#### Scenario: A reply sent before the read settles the brief

- **WHEN** an agent sends a brief's sender a message after the brief was sent,
  and only then reads the brief
- **THEN** the brief is not unanswered, and a restart into a new conversation
  reopens it once, unless the agent has written to the sender since reading it

#### Scenario: Nothing to add after the brief comes back

- **WHEN** such a brief has been reopened by one restart, and the new
  conversation reads it, writes to nobody and is restarted into another
- **THEN** the brief stays read and its sender gets no second notice

#### Scenario: A second brief crosses with a report on the first

- **WHEN** an agent reads a first brief, its sender sends a second, and the
  agent reports on the first and only then reads the second
- **THEN** a restart into a new conversation reopens the second brief and not
  the first

#### Scenario: An older message does not

- **WHEN** an agent's last message to a sender is older than the brief that
  sender then sends, and the agent reads the brief
- **THEN** the brief is unanswered

#### Scenario: Writing to someone else does not

- **WHEN** an agent reads a brief and then messages a third agent only
- **THEN** the brief is still unanswered

#### Scenario: A dispatched task's goal is never owed

- **WHEN** an agent reads the goal `dispatch-task` delivered and reports the
  task with `complete-task` alone
- **THEN** it holds no unanswered message

#### Scenario: A brief from an agent that is gone

- **WHEN** an agent reads a brief and its sender is then removed
- **THEN** the brief is not unanswered

#### Scenario: A notice neither asks nor answers

- **WHEN** Knot sends a brief's sender a notice on the recipient's behalf
- **THEN** the sender owes no reply to it, and the brief is still unanswered

#### Scenario: A broadcast is never owed

- **WHEN** an agent reads a broadcast and replies to no one
- **THEN** it holds no unanswered message
