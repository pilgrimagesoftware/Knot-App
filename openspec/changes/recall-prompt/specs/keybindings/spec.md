## ADDED Requirements

### Requirement: Recalling a prompt by shortcut

⌥⌘Z on macOS, and Ctrl+Alt+Z elsewhere, SHALL recall the selected agent's most
recent prompt, as Edit > Recall Prompt does. The binding SHALL be fixed: it is
not in the Keyboard settings pane, and a customization that would take ⌥⌘Z
SHALL be refused as a conflict, like any fixed shortcut.

#### Scenario: Pressing the key

- **WHEN** the selected agent's prompt is queued behind a running turn and the
  user presses ⌥⌘Z
- **THEN** the prompt leaves the queue and is put back in the composer

#### Scenario: The key off macOS

- **WHEN** the same happens on Linux or Windows and the user presses
  Ctrl+Alt+Z
- **THEN** the prompt leaves the queue and is put back in the composer
