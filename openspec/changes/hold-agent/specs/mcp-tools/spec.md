# Spec Delta

## MODIFIED Requirements

### Requirement: A task may start its assignee on a fresh conversation

A `plan-tasks` task MAY carry `resetContext` true. Dispatching it SHALL
deliver its goal as any dispatch does, and then restart the assignee without
its conversation as soon as the assignee is neither Working nor awaiting
input. The system SHALL NOT nudge the assignee to read its inbox until that
restart has happened. `plan-tasks` and `task-status` SHALL report
`resetContext` on each task that carries it.

Until that restart, `check-messages` SHALL leave the task's message out of its
result and unread, whatever options it is called with, and SHALL return a
`notice` telling the assignee that a task is waiting and that it is delivered
once the assignee ends its turn (#627). Other messages SHALL be returned as
usual. Any restart into a new conversation SHALL release the task.

While the assignee is held (`agent-hold`) the restart SHALL wait, and the hold's
own rules for `check-messages` SHALL apply instead of the two above on other
messages and the `notice`.

#### Scenario: An idle assignee starts fresh

- **WHEN** a `resetContext` task is dispatched to an idle agent
- **THEN** the agent is restarted on a new conversation, and then nudged to
  read the task

#### Scenario: A working assignee finishes first

- **WHEN** a `resetContext` task is dispatched to an agent that is Working
- **THEN** the agent is not restarted until it stops working

#### Scenario: The assignee checks its inbox before the restart

- **WHEN** an assignee with a `resetContext` restart due calls
  `check-messages`, with or without `markAsRead` or `includeRead`
- **THEN** the result has a `notice` and does not list the task, which stays
  unread, and any other message is listed as usual

#### Scenario: The held task is delivered once

- **WHEN** that restart has happened and the agent calls `check-messages`
- **THEN** the task is listed, with no `notice`, and a further call does not
  list it again

#### Scenario: A task without it keeps the conversation

- **WHEN** a task without `resetContext` is dispatched
- **THEN** the assignee is not restarted

#### Scenario: A held assignee

- **WHEN** a `resetContext` task is dispatched to an idle agent the user is
  holding
- **THEN** it is restarted only after the hold ends, and then nudged to read
  the task

### Requirement: close-agent

`close-agent` SHALL require the caller's `agentId` and a `target`. It SHALL
close the target only if the caller created it; otherwise it SHALL fail with a
message stating the caller may only close agents it created.

A held target SHALL NOT be closed; see `agent-hold`.

#### Scenario: Cannot close a user-created agent

- **WHEN** an agent calls `close-agent` targeting an agent it did not create
- **THEN** the call fails and nothing is closed

#### Scenario: Cannot close a held agent

- **WHEN** an agent calls `close-agent` targeting an agent it created that the
  user is holding
- **THEN** the call fails and nothing is closed
