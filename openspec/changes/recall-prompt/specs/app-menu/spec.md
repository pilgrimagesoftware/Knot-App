## ADDED Requirements

### Requirement: Edit > Recall Prompt

The Edit menu SHALL list a **Recall Prompt** item directly after Find File…,
bound to ⌥⌘Z (Ctrl+Shift+R off macOS). Choosing it SHALL recall the selected
agent's most recent prompt, as `acp-panel-ui`'s "Recalling a prompt" and
`queued-message-management`'s "Recalling a queued prompt" describe. It SHALL be
enabled only while the selected agent's conversation is on screen and it has a
prompt to recall.

#### Scenario: Nothing to recall

- **WHEN** the selected agent is idle with nothing queued
- **THEN** Edit > Recall Prompt is disabled
