## ADDED Requirements

### Requirement: Recalling a prompt

While a turn is running, the prompt that started it SHALL offer a Recall control.
Recall SHALL stop the turn the way the stop control does, and SHALL put the
prompt back in the composer as the user wrote it: its text, with the files it
had attached shown as attachments again, and the caret at the end. Output of a
`!` command that went with the prompt SHALL NOT be put back.

#### Scenario: Recalling a prompt with a typo

- **WHEN** the user's prompt is running and the user recalls it
- **THEN** the turn is stopped and the composer holds the prompt, with the caret
  at the end

#### Scenario: Attachments come back

- **WHEN** the recalled prompt was sent with a file attached
- **THEN** the composer shows that file as an attachment again, and its text
  holds no `Attached:` line

### Requirement: Recall keeps the composer's draft

If the composer already holds text when a prompt is recalled, the recalled
prompt SHALL go before it, separated by a blank line. The composer's text SHALL
NOT be discarded.

#### Scenario: A draft already started

- **WHEN** the composer holds "and run the tests" and the user recalls the
  running prompt
- **THEN** the composer holds the prompt, a blank line and "and run the tests"

### Requirement: A recalled prompt stays in the conversation

A recalled prompt SHALL stay in the conversation, drawn muted and marked
"Recalled", together with any partial response, because the agent has received
it. A prompt SHALL be recalled at most once.

#### Scenario: The partial response stays

- **WHEN** the agent had begun answering when the prompt was recalled
- **THEN** the prompt, marked "Recalled", and the partial response both remain

#### Scenario: Recalling twice

- **WHEN** the user has recalled the running prompt and chooses Recall again
  before the turn ends
- **THEN** nothing more happens

### Requirement: Recall is only for the running turn's prompt

Recall SHALL NOT be offered for a prompt whose turn has ended, for an earlier
prompt, once another prompt has been steered into the turn, or for a prompt Knot
sent of its own accord, such as an inbox check.

#### Scenario: A finished turn

- **WHEN** the prompt's turn has ended
- **THEN** the prompt shows no Recall control and Recall does nothing

#### Scenario: A steered prompt

- **WHEN** the user steered a second message into the running turn
- **THEN** neither prompt offers Recall
