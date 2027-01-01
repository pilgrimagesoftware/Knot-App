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
