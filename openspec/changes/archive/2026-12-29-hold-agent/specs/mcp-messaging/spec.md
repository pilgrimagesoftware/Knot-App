# Spec Delta

## MODIFIED Requirements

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
