# Spec Delta

## MODIFIED Requirements

### Requirement: A scheduled run never discards the agent's work

A run SHALL be skipped, and recorded as skipped with the reason, when the
agent is busy: it has a turn in progress, a pending permission request, a
pending question card, a queued prompt, or an unanswered message it holds.
A turn in progress is not waited for (#553): a start when it ended would
replace the conversation the user was in all the same.

A run SHALL also be skipped when the agent's live session started, or
finished a turn, within 30 minutes before the run was due
(`SCHEDULE_RECENT_ACTIVITY`): the session is in use, and a new conversation
would replace one the user is working in. Only a live session counts: one
whose adapter has ended, crashed or exited is not running, and the run
starts it. A session idle for longer SHALL be started as configured.

Each skip SHALL be logged, and a skip for a turn in progress or for recent
activity SHALL be noted in the agent's conversation. The next occurrence is
unaffected.

A run SHALL also be skipped, and recorded as skipped because the agent is
held, while the user is holding it (`agent-hold`).

#### Scenario: Busy at run time

- **WHEN** a run comes due while the agent is working
- **THEN** the turn continues, no new conversation is started, the run is
  recorded as skipped, and the conversation notes "Scheduled start at 08:00
  skipped: a turn was in progress"

#### Scenario: Started by hand shortly before the run

- **WHEN** the agent was started by hand at 07:53, its startup prompt's turn
  ended at 07:57, and its 08:00 run comes due with nothing in progress
- **THEN** the run is skipped because the session was in use, the
  conversation notes "Scheduled start at 08:00 skipped: session active since
  07:57", and the session continues

#### Scenario: Idle for longer than the window

- **WHEN** the agent's session last finished a turn 31 minutes before its run
- **THEN** the run starts the agent in a new conversation, as configured

#### Scenario: A session whose adapter ended

- **WHEN** the agent's adapter exited 5 minutes before its run
- **THEN** the session is not live, so the run starts the agent

#### Scenario: An unanswered brief

- **WHEN** a run comes due for an idle agent that holds an unanswered message
- **THEN** the run is skipped because the agent owes a reply, and the message
  stays as it was

#### Scenario: A question card waiting for an answer

- **WHEN** a run comes due while the agent's question card is pending
- **THEN** the run is skipped and recorded as skipped because a question is
  waiting for an answer, and the card stays as it was

#### Scenario: A held agent

- **WHEN** a run comes due for an idle agent the user is holding
- **THEN** the run is skipped, its row says the agent was held, and the
  conversation stays

### Requirement: Idle means nothing is happening and nobody is looking

An agent SHALL count as idle only while it has no turn in progress, no
running subagents, no queued prompt, no pending permission request, no
pending question card, no unanswered message it holds, and no running
background process its latest turn started. Typing, sending, or scrolling in
its conversation or terminal SHALL restart the idle period.

A held agent (`agent-hold`) SHALL NOT count as idle.

#### Scenario: Scrolling back counts as activity

- **WHEN** the user scrolls an agent's conversation 25 minutes into a
  30-minute idle period
- **THEN** the idle period starts again from that moment

#### Scenario: An unanswered brief keeps it awake

- **WHEN** an agent's turn has ended but it holds a message it has not
  answered
- **THEN** it is not idle, and is neither deactivated nor reset, until it
  answers

#### Scenario: A background process keeps it awake

- **WHEN** an agent's turn has ended but a test run it started is still
  running
- **THEN** the agent is not idle until that process ends

#### Scenario: A hold keeps it awake

- **WHEN** the user holds an agent and leaves it for longer than its idle
  period
- **THEN** it is neither deactivated nor reset
