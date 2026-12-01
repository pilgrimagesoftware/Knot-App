# Spec Delta

## ADDED Requirements

### Requirement: Pinning messages

The user SHALL be able to pin any prompt or response in an agent's
conversation, including messages other agents sent in, from the message's
hover controls, and unpin it the same way. Tool-call cards, shell command
cards, notices and errors SHALL NOT be pinnable.

While an agent has pinned messages, its panel SHALL show them in a strip above
the conversation, most recently pinned first, one line each: whether it is a
prompt or the agent's response, when it was sent, and the message's first
line, truncated to fit. At most three SHALL show at once; when there are
more, a control SHALL say how many more there are and expand the list.

Clicking a pinned item SHALL scroll the conversation to that message, stop
following new output, and briefly highlight the message. Each item SHALL have
a control that unpins it.

Pins SHALL last for the life of the agent's session. They are not persisted
across a restart of the session.

#### Scenario: Pinning a response

- **WHEN** the user pins an agent's response
- **THEN** the strip shows it, marked as a response, with its first line

#### Scenario: Jumping to a pinned message

- **GIVEN** a pinned message that has scrolled out of view
- **WHEN** the user clicks it in the strip
- **THEN** the conversation scrolls to the message, stops following new
  output, and highlights the message briefly

#### Scenario: Unpinning

- **WHEN** the user unpins a message from the strip or from the message
- **THEN** it leaves the strip, and with no pins left the strip is gone

#### Scenario: More pins than fit

- **GIVEN** five pinned messages
- **THEN** the strip shows the three most recently pinned and a control for
  two more, which shows all five
