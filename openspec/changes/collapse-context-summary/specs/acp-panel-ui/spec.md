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

### Requirement: An opened context summary can be selected and copied

A shown context summary SHALL be rendered as Markdown, as a reply is, and its
text SHALL be selectable. While it is shown, a copy control beside its line
SHALL put the whole summary on the clipboard and say that it did.

#### Scenario: Selecting part of the summary

- **WHEN** the summary is shown and the user drags across its text
- **THEN** the text dragged across is selected

#### Scenario: Copying the summary

- **WHEN** the summary is shown and the user activates its copy control
- **THEN** the clipboard holds the summary, and a notice says it was copied

### Requirement: Find searches context summaries

The conversation's find SHALL search context summaries, collapsed or shown, as
they read rather than as their Markdown is written. When a match inside a
collapsed summary becomes the current match, the summary SHALL open, and the
conversation SHALL scroll to the match. A summary find opened SHALL stay open
after the find moves to another match or closes, as one the user opened does:
closing it again is the user's choice, and closing it under them would move
the conversation they are reading.

#### Scenario: A match inside a collapsed context summary

- **WHEN** a collapsed context summary holds `needle`, and the user types
  `needle` in the find bar and steps to that match
- **THEN** the match is counted, the summary opens, and the conversation
  scrolls to the match

#### Scenario: A summary find opened stays open

- **WHEN** find has opened a summary to show a match, and the user steps to
  a match outside it or closes the find bar
- **THEN** the summary stays open
