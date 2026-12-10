## ADDED Requirements

### Requirement: Recalling a prompt by shortcut

⌥⌘Z on macOS, and Ctrl+Shift+R elsewhere, SHALL recall the selected agent's
most recent prompt, as Edit > Recall Prompt does. Off macOS the chord SHALL NOT
be Ctrl+Alt with a printable key, which AltGr types on Windows (#568), nor
Ctrl+Shift+Z, which is Redo in most Linux applications. The binding SHALL be fixed: it is
not in the Keyboard settings pane, and a customization that would take ⌥⌘Z
SHALL be refused as a conflict, like any fixed shortcut.

#### Scenario: Pressing the key

- **WHEN** the selected agent's prompt is queued behind a running turn and the
  user presses ⌥⌘Z
- **THEN** the prompt leaves the queue and is put back in the composer

#### Scenario: The key off macOS

- **WHEN** the same happens on Linux or Windows and the user presses
  Ctrl+Shift+R
- **THEN** the prompt leaves the queue and is put back in the composer

#### Scenario: An AltGr character is not the key

- **WHEN** a turn is running on Windows and the user types AltGr+Z (`ż` on a
  Polish layout), which arrives as Ctrl+Alt+Z
- **THEN** the turn keeps running and nothing is recalled
