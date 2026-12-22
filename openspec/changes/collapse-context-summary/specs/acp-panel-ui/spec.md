# Spec Delta

## ADDED Requirements

### Requirement: A context summary is collapsed

A replayed user message chunk that holds the summary Claude Code wrote when the
conversation ran out of context SHALL NOT be shown as a user message. It SHALL
be shown as its own entry, collapsed by default.

A chunk is such a summary when both are true:

- its `_meta["_claude/origin"].kind` is absent, or is anything other than
  `human` or `channel`;
- its text, with leading whitespace ignored, starts with "This session is
  being continued from a previous conversation".

A chunk that only quotes the phrase after other text is not a summary. A
`human` or `channel` origin keeps a chunk the user's, whatever its text. This
check comes before the harness-injected rules.

The entry SHALL hold the summary without the framing written for the model:
the preamble line, any `<system-reminder>` blocks right after it, the
`Summary:` label, and anything from the line "If you need specific details
from before compaction" or "(Please) continue the conversation from where"
onward. When stripping leaves nothing, the entry SHALL hold the chunk's whole
text.

Collapsed, the entry SHALL be one line, with a disclosure chevron and a
localized label. Activating it SHALL show the summary below the line, and
activating it again SHALL hide it. The control SHALL be reachable with Tab,
and Enter or Space SHALL toggle it. The entry SHALL NOT join the user message
before or after it.

#### Scenario: A compacted session is resumed

- **WHEN** a conversation whose replay holds a continuation message is loaded
- **THEN** one collapsed row is shown where that message was, and no user
  message is shown for it

#### Scenario: Opening the summary

- **WHEN** the user clicks the collapsed row, or focuses it and presses Enter
- **THEN** the summary text is shown below it, and doing it again hides it

#### Scenario: A prompt that quotes the preamble

- **WHEN** a replayed user message reads `why does it say "This session is
  being continued from a previous conversation"?`
- **THEN** it is shown as the user's message
