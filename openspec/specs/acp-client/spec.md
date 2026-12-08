# acp-client Specification

## Purpose
Lets Knot drive an ACP-speaking agent subprocess as a structured session
(prompts, streaming updates, tool calls, permission requests) instead of a
character stream, independent of any specific agent type.

## Requirements

### Requirement: Transport and framing
The system SHALL communicate with an ACP agent as a spawned subprocess,
sending and receiving JSON-RPC 2.0 messages framed over the subprocess's
stdio. The system SHALL support both individual JSON-RPC messages and
batched arrays on both directions.

#### Scenario: Malformed message from the subprocess
- **WHEN** the subprocess writes a line that is not valid JSON-RPC
- **THEN** the system discards that line, logs it, and keeps the connection
  open rather than tearing down the session

### Requirement: Capability negotiation
On connecting to a subprocess, the system SHALL send an `initialize` request
carrying its own protocol version and capabilities, and SHALL record the
agent's declared protocol version and capabilities from the response before
issuing any other request.

The client capabilities SHALL advertise form-mode elicitation
(`clientCapabilities.elicitation.form`). They SHALL NOT advertise URL-mode
elicitation.

#### Scenario: Unsupported protocol version
- **WHEN** the agent's `initialize` response reports a protocol version the
  client does not support
- **THEN** the system SHALL fail the connection with a typed error instead of
  proceeding to session creation

#### Scenario: Form elicitation is advertised
- **WHEN** the system sends `initialize` to any agent
- **THEN** the request's client capabilities include `elicitation.form`, and
  do not include `elicitation.url`

### Requirement: Session lifecycle
The system SHALL support creating a new session (`session/new`), resuming a
prior session (`session/load`) when the agent's capabilities advertise
support for it, sending a prompt (`session/prompt`), cancelling the active
turn (`session/cancel`), and closing the session. Each session is identified
by the id returned from `session/new` or `session/load`.

#### Scenario: Resume unsupported
- **WHEN** the caller requests `session/load` for an agent whose capabilities
  do not advertise session loading
- **THEN** the system SHALL return a typed "not supported" error without
  sending the request

### Requirement: Streaming session updates
The system SHALL deliver `session/update` notifications to the caller as an
ordered stream distinguishing at least: text deltas, user message chunks,
tool-call start/update/result, diffs, and turn-end (with a stop reason). Text
deltas for the same message SHALL be deliverable in arrival order without the
caller needing to re-request the message.

User message chunks (`user_message_chunk`) are how an agent replays the
user's side of a conversation during `session/load`. They SHALL be delivered
as their own kind, not dropped as unknown, so a caller can show a restored
conversation's prompts between its replies.

A tool-call start and a tool-call update SHALL carry two things the client
currently discards, when the agent sends them: the call's raw input, and the
notification's metadata envelope. Both SHALL be delivered unparsed and
unmodified.

The protocol's own `kind` is an icon hint and its `title` is prose written for
a human, so neither identifies what tool ran. Adapters therefore identify a
call out of band — in the metadata envelope, and in vendor fields alongside it
— and a client that cannot see those fields cannot recognize a particular tool
call at all. Carrying them is what lets a caller recognize one, such as a
delegation, rather than guess from a label it would also have to keep in step
with the adapter's translations.

A tool call carrying neither field SHALL be delivered with neither, and an
absent field SHALL be distinguishable from an empty one.

#### Scenario: Turn ends mid tool call
- **WHEN** the agent reports a turn-end update while a tool call is still
  open
- **THEN** the system SHALL surface the tool call's last known state alongside
  the turn-end event rather than dropping it

#### Scenario: A replayed prompt is delivered as the user's
- **WHEN** the agent sends a `user_message_chunk` update while loading a
  session
- **THEN** the system SHALL deliver it as a user message chunk carrying its
  text

#### Scenario: Raw input reaches the caller
- **WHEN** the agent sends a tool-call start carrying raw input
- **THEN** the caller receives that raw input unmodified alongside the call's
  kind, title and status

#### Scenario: The metadata envelope reaches the caller
- **WHEN** the agent sends a tool-call start carrying a metadata envelope
- **THEN** the caller receives that envelope unmodified, including any
  vendor-specific keys within it

#### Scenario: A tool call without either field
- **WHEN** the agent sends a tool-call start carrying no raw input and no
  metadata
- **THEN** the caller receives the call with neither, distinguishably from a
  call whose raw input or metadata was empty

#### Scenario: An update does not blank what the start carried
- **WHEN** a tool-call update arrives carrying only a status change
- **THEN** the raw input and metadata the caller already holds for that call
  are left intact

### Requirement: Permission requests
When the agent sends a `session/request_permission` request, the system
SHALL surface it to the caller as a distinct event carrying the tool call's
id, the action's human-readable title when the agent provides one, and the
available options, and SHALL block sending the caller's decision back to the
agent until the caller responds.

#### Scenario: Session closed while a permission request is pending
- **WHEN** the caller closes the session before responding to a pending
  permission request
- **THEN** the system SHALL respond to the agent with a decline rather than
  leaving the request unanswered

#### Scenario: The request carries the tool call's title
- **WHEN** the agent's permission request includes a `title` for the tool call
- **THEN** the surfaced event includes that title alongside the call's id

#### Scenario: A request without a title is still surfaced
- **WHEN** the agent's permission request carries no tool call title
- **THEN** the event reports no title, and the request is surfaced and answer
  exactly as before

### Requirement: Subprocess exit and error handling
The system SHALL treat unexpected subprocess exit, a broken stdio pipe, or a
JSON-RPC error response to an in-flight request as session-ending conditions
that are reported to the caller with the exit code or error payload, never
as a panic.

#### Scenario: Subprocess crashes mid-turn
- **WHEN** the subprocess exits while a prompt turn is in progress
- **THEN** the system reports the session as ended with the process exit code,
  and any pending prompt/permission futures resolve with an error

### Requirement: A loaded session keeps the id it was loaded by

A successful `session/load` SHALL identify the session by the `sessionId` its
response carries when it carries one, and otherwise by the `sessionId` the
request named. ACP's `LoadSessionResponse` defines no `sessionId`: a loaded
session continues under the id it was asked for. A response without one SHALL
NOT be treated as a failure.

`codex-acp` 2.0.0 answers `session/load` with its models, modes and config
options and no `sessionId`. Treating that as an error made every Codex load
fall back to a fresh session.

#### Scenario: A load response with no session id

- **WHEN** the caller loads session `thread-7` and the agent's successful
  response has no `sessionId`
- **THEN** the loaded session is identified as `thread-7`

#### Scenario: A load response naming its session

- **WHEN** the agent's successful load response carries a `sessionId`
- **THEN** the loaded session is identified by that id

### Requirement: User message chunks keep their metadata

A `user_message_chunk` SHALL be delivered with its `_meta` envelope, verbatim,
alongside its text, or with none when the agent sent none. Not every replayed
user message was typed by the user. An adapter may say who produced one: Claude
Code's origin is `_claude/origin`. A caller can only tell the two apart if the
metadata reaches it.

#### Scenario: An origin tag reaches the caller

- **WHEN** an agent sends a `user_message_chunk` whose `_meta` carries
  `_claude/origin` with kind `task-notification`
- **THEN** the delivered chunk carries that `_meta`

#### Scenario: A chunk without metadata

- **WHEN** an agent sends a `user_message_chunk` with no `_meta`
- **THEN** the delivered chunk carries its text and no metadata

### Requirement: Permission decisions resolve by option kind

Each permission option SHALL be surfaced with its `kind` (`allow_once`,
`allow_always`, `reject_once`, `reject_always`) when the agent sends a known
one. An unknown or malformed kind SHALL leave that option without a kind,
and SHALL NOT discard the request's other options.

A decision SHALL be answered with the option of its own kind, never by the
options' order or wording:

- Allow SHALL answer with the `allow_once` option.
- Always Allow SHALL answer with the `allow_always` option.
- Deny SHALL answer with the `reject_once` option, else the `reject_always`
  option.
- A direct choice SHALL answer with the chosen option.

A decision whose kind the request does not offer SHALL NOT be answered with
some other option.

When no option carries a kind, Allow SHALL answer with no option, since
nothing says which allows once; the user chooses an option by name. Deny SHALL
choose an option only when its whole id or name, in any letter case, is a
refusal (`deny`, `reject`, `reject_once`, `no`) and neither reads as allowing
(`allow`, `allow_once`, `allow_always`, `always`, `yes`, and the like). When no
option is a refusal,
Deny SHALL answer `cancelled`. No decision SHALL answer with an option id the
agent did not offer. An option that does not parse SHALL be dropped without
discarding the others.

A request SHALL also surface its tool call's `kind` and `rawInput` when
`params.toolCall` carries them.

#### Scenario: Always Allow listed first

- **WHEN** an agent offers Always Allow, Allow and Reject, in that order,
  and the user allows
- **THEN** the agent receives the Allow option's id, not Always Allow's

#### Scenario: Always Allow chosen

- **WHEN** the user chooses Always Allow on that request
- **THEN** the agent receives the Always Allow option's id

#### Scenario: Deny on a Reject option

- **WHEN** the agent's refusal option is named "Reject" with kind
  `reject_once`, and the user denies
- **THEN** the agent receives that option's id

#### Scenario: An option that only mentions a refusal

- **WHEN** an agent offers kind-less options "Never deny again (allow always)"
  and "Fine", and the user denies
- **THEN** the request is answered `cancelled`, not with either option

#### Scenario: Allow without kinds

- **WHEN** an agent offers options with no kinds, the first allowing always,
  and the user allows by key
- **THEN** no option is answered and the request stays pending

#### Scenario: An unknown kind

- **WHEN** one option carries a kind this client does not know
- **THEN** the request still offers every option, that one without a kind

### Requirement: Steering a running turn

The system SHALL record that an agent supports steering when its `initialize`
response carries `_meta.steering.supported` true, and only then SHALL send
`_session/steering` to hand a prompt to the session's running turn, asking for
`promptRequired` when no turn is running. The system SHALL report the outcome
as injected, started a new turn, or prompt required.

#### Scenario: An agent that advertises steering

- **WHEN** an agent's `initialize` response carries
  `_meta.steering.supported: true`
- **THEN** the client records that it supports steering

#### Scenario: Steering into a running turn

- **WHEN** the client steers a prompt while the agent's turn is running
- **THEN** it sends `_session/steering` with
  `_meta.steering.idleBehavior: "promptRequired"`, and reports the outcome as
  injected

#### Scenario: No running turn to steer

- **WHEN** the agent answers a steer with `promptRequired`
- **THEN** the client reports that the prompt must be sent as a new turn

#### Scenario: An agent without steering

- **WHEN** the agent's `initialize` response does not advertise steering
- **THEN** the client refuses to steer without sending anything

### Requirement: Form elicitation requests
When the agent sends an `elicitation/create` request in form mode, the system
SHALL parse its schema into typed fields (single choice, multiple choice,
text, number, boolean) in the order the agent listed them, SHALL surface it to
the caller as a distinct event carrying the fields, the form's message and the
tool call's id when there is one, and SHALL hold the reply until the caller
answers.

#### Scenario: A question with choices is surfaced in order
- **WHEN** the agent sends a form with a single-choice field, its free-text
  field, a multiple-choice field and its free-text field, in that order
- **THEN** the surfaced event lists the four fields in that order, each
  choice with its value, title and description

#### Scenario: Field order survives more than nine fields
- **WHEN** the agent sends a form whose fields are named `question_0` to
  `question_11`
- **THEN** the fields are surfaced in the order sent, not sorted by name

#### Scenario: Stop cancels a pending form
- **WHEN** the caller cancels the session's turn while a form is pending
- **THEN** the system replies `cancel` to the form

#### Scenario: Session end cancels a pending form
- **WHEN** the session ends while a form is pending
- **THEN** the system replies `cancel` rather than leaving it unanswered

### Requirement: Form answers are typed per field
The caller's answer to a form SHALL be sent as `accept` with each filled field
typed as the field declares (a string for a single choice or text, an array of
strings for a multiple choice, a number, a boolean) and empty optional fields
left out, as `decline` when the user skips, or as `cancel`.

#### Scenario: Answers are typed per field
- **WHEN** the caller submits a single choice, two choices of a multiple-choice
  field and leaves an optional text field empty
- **THEN** the reply is `accept` with the single choice as a string, the
  multiple choice as an array of two strings, and no entry for the empty field

#### Scenario: Skip declines
- **WHEN** the caller skips the form
- **THEN** the reply is `decline`

### Requirement: Unrenderable forms are refused
An `elicitation/create` the system cannot render (URL mode, a nested object, a
field type outside those the system parses) or whose `sessionId` is missing or
names no open session SHALL be answered at once with a JSON-RPC
invalid-params error and SHALL NOT be surfaced to the caller.

#### Scenario: An unrenderable form is refused without a card
- **WHEN** the agent sends an `elicitation/create` in URL mode, or a form with
  a nested object field
- **THEN** the system answers with an invalid-params error at once and
  surfaces no event

#### Scenario: A form for an unknown session is refused
- **WHEN** the agent sends a form elicitation whose `sessionId` is missing or
  is not a session the client has open
- **THEN** the system answers with an invalid-params error at once and
  surfaces no event

### Requirement: Withdrawn requests
When the agent sends `$/cancel_request` for a request it is still waiting on
(a permission request or a form elicitation), the system SHALL answer that
request with the request-cancelled error (`-32800`), SHALL stop waiting for
the caller's answer, and SHALL tell the caller the request is resolved so its
prompt is removed. A `$/cancel_request` for an id that is not pending SHALL be
ignored.

#### Scenario: The agent withdraws a question
- **WHEN** a form elicitation is pending and the agent sends
  `$/cancel_request` with its id
- **THEN** the system answers it with `-32800` and the caller is told it is
  resolved

#### Scenario: The agent withdraws a permission request
- **WHEN** a permission request is pending and the agent sends
  `$/cancel_request` with its id
- **THEN** the system answers it with `-32800` and the caller is told it is
  resolved, so the permission prompt is removed

#### Scenario: A late answer is not sent
- **WHEN** the caller answers a request after the agent withdrew it
- **THEN** no second reply is sent for that id

#### Scenario: An unknown id is ignored
- **WHEN** the agent sends `$/cancel_request` for an id that is not pending
- **THEN** nothing is sent and no prompt changes
