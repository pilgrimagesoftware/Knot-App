## ADDED Requirements

### Requirement: Creation confirmation is opt-in

The confirmation of MCP-created commands and distant worktrees SHALL be a
setting in the MCP settings pane, off by default. While it is off those calls
SHALL run without a dialog, whether or not there is a UI to ask.

#### Scenario: Off by default

- **WHEN** an agent calls `create-agent` with a shell command on a fresh install
- **THEN** the agent is created with no dialog

### Requirement: A waiting confirmation has no time limit

Knot SHALL NOT time out a waiting call. When the window that
shows the dialog is not the active one and desktop notifications are enabled,
Knot SHALL raise a notification naming the requesting agent. A
`notifications/cancelled` for the call, or a disconnect, SHALL drop it.

#### Scenario: On, and the user is elsewhere

- **WHEN** the setting is on, the call needs confirmation and the window is not
  active
- **THEN** a desktop notification appears and the call keeps waiting

#### Scenario: The client cancels

- **WHEN** the client sends `notifications/cancelled` for a waiting call
- **THEN** the call is dropped and its request can no longer be allowed

### Requirement: A launched Claude agent waits for the answer

A Claude session started while the setting is on SHALL be given a one-hour
tool call limit for Knot's MCP server only. A `MCP_TOOL_TIMEOUT` the user set
in the environment or a Claude settings file SHALL be left in charge. Other
agent types keep their client's limit, which Knot cannot set per server.

#### Scenario: The user answers late

- **WHEN** the setting is on and the user answers after six minutes
- **THEN** a Claude agent's call is still waiting and receives the answer

#### Scenario: The user chose a limit

- **WHEN** `MCP_TOOL_TIMEOUT` is set
- **THEN** Knot adds no limit of its own
