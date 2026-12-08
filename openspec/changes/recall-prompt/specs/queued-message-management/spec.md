## ADDED Requirements

### Requirement: Recalling a queued prompt

When the user's most recent prompt is still queued, Recall SHALL take it out of
the queue and put it back in the composer as the user wrote it, ahead of any
text already there, separated by a blank line. It SHALL NOT stop the running
turn. The newest queued prompt the user wrote SHALL be the one taken. A prompt
already being steered into the turn, and a prompt Knot queued of its own accord,
SHALL NOT be taken.

#### Scenario: Recalling a queued prompt

- **WHEN** a turn is running, the user's prompt is queued behind it, and the
  user chooses Recall
- **THEN** the prompt leaves the queue, the composer holds it, and the running
  turn continues

#### Scenario: Only Knot's own prompts queued

- **WHEN** the queue holds only an inbox nudge
- **THEN** Recall leaves the queue as it is
