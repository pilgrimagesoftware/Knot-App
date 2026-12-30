# agent-hold Specification

## Purpose

Defines how a user holds an agent while reading its conversation: what waits
during a hold, what ends it, and where it is set and shown.

## Requirements

### Requirement: Holding an agent

Every finished response's action bar SHALL carry a control that holds the
agent, and releases it while it is held. A hold SHALL apply to the agent, not
to the response it was set from. Holding SHALL stop the panel following new
output. It SHALL NOT stop a turn that is running.

The agent row context menu SHALL offer Hold Agent for a running agent with a
panel conversation, and Release Agent for a held one, never both, and neither
for a shell agent. The menu bar's Agents menu SHALL carry both items, enabled
as they apply to the selected agent, and so SHALL the in-window menu on
platforms with no menu bar. Choosing one SHALL do what the response's control
does.

A hold SHALL be kept in memory only. Restarting or deactivating the agent
SHALL end it. Closing its window SHALL NOT. When its session is started again,
the hold SHALL stay if the conversation resumed, and SHALL end before anything
is sent if a new one started instead.

#### Scenario: Hold from a response

- **WHEN** the user activates Hold on a response
- **THEN** the agent is held, and the control on each of its responses reads
  Release

#### Scenario: Keyboard

- **WHEN** the user moves focus to the control with Tab and presses Space or
  Return
- **THEN** it acts as a click does

#### Scenario: Hold from a menu during a turn

- **WHEN** a turn is running and the user chooses Hold Agent in the Agents menu
- **THEN** the selected agent is held as its response control would hold it,
  the turn goes on, and the menu offers Release Agent

#### Scenario: No agent to hold

- **WHEN** no agent is selected, or the selected one is a shell or not running
- **THEN** Hold Agent and Release Agent are disabled in the Agents menu

#### Scenario: App restart

- **WHEN** Knot is restarted while an agent is held
- **THEN** the agent is not held

#### Scenario: The window is reopened and the conversation resumes

- **WHEN** the window of a held agent is closed and opened again, and its
  conversation is loaded
- **THEN** the agent is still held

#### Scenario: The window is reopened on a new conversation

- **WHEN** the same happens and the conversation cannot be loaded
- **THEN** the agent is not held, and the new session is registered as usual

### Requirement: A held agent's messages wait

While an agent is held, the system SHALL NOT send it an inbox nudge, and SHALL
withdraw one still waiting in its prompt queue. Messages to it SHALL be
accepted and kept unread. When the hold ends with unread messages, the
agent SHALL be nudged once, under the usual conditions, even about one it was
nudged about before or during the hold: the hold may have withheld that message
from the turn the nudge started.

#### Scenario: A message arrives during a hold

- **WHEN** a message is sent to a held, idle agent
- **THEN** the send succeeds, no prompt is delivered, and the message stays
  unread

#### Scenario: A nudge was already queued

- **WHEN** the user holds an agent whose queue contains an inbox nudge
- **THEN** the nudge leaves the queue without being sent

#### Scenario: Release

- **WHEN** the user releases an idle agent that received three messages while
  held
- **THEN** it is nudged once

#### Scenario: Held during the turn a nudge started

- **WHEN** an agent is nudged about a message, the user holds it before it
  reads the message, and then releases it
- **THEN** it is nudged again once it is idle

#### Scenario: Held after reading

- **WHEN** the agent had already read the message when the user held it
- **THEN** the release sends no nudge

### Requirement: check-messages during a hold

While an agent is held, `check-messages` SHALL leave every unread message out
of its result and unread, whatever options it is called with, and SHALL return
a `notice` saying that the user has put the agent on hold, that it should end
its turn, and that it will be prompted once the hold ends. The notice SHALL be
returned whether or not messages are waiting. It SHALL replace the notice for
a task awaiting a fresh conversation, and SHALL NOT promise a restart.

#### Scenario: A working agent checks its inbox

- **WHEN** a held agent in a turn calls `check-messages` with unread messages
  waiting
- **THEN** the result lists none of them, has the hold notice, and they stay
  unread

#### Scenario: A restart is also due

- **WHEN** a held agent with a `resetContext` restart due calls
  `check-messages`
- **THEN** the result has the hold notice only

### Requirement: The user's prompt ends a hold and goes first

A hold SHALL end when a prompt the user sent is handed to the agent, whether
sent directly, taken from the queue, or steered into the running turn. That
prompt SHALL reach the agent before any inbox nudge. While it waits in the
queue the agent SHALL stay held. A broadcast by the user is a prompt from the
user to each agent it reaches, and SHALL end each one's hold in the same way. A prompt Knot sends by itself, a `!` command,
and an answer to a permission request or a question card SHALL NOT end a hold.

#### Scenario: Answering an idle agent

- **WHEN** the user sends a prompt to a held, idle agent with unread messages
- **THEN** the prompt is delivered, the hold ends, and the nudge follows once
  that turn ends

#### Scenario: Answering during a turn

- **WHEN** the user sends a prompt to a held agent in a turn
- **THEN** the agent stays held until that turn ends and the prompt is
  delivered, and the nudge comes after it

#### Scenario: The queued answer is deleted

- **WHEN** the user deletes that prompt before it is delivered
- **THEN** the agent is still held

#### Scenario: A broadcast

- **WHEN** the user broadcasts to all agents while one of them is held and idle
- **THEN** that agent gets the prompt and is no longer held

### Requirement: Autopilot does not answer for a held agent

While an agent is held, a reply Autopilot wrote for the user SHALL NOT be sent
or queued, and one already queued, or handed back by a steer, SHALL be
withdrawn. The conversation SHALL
note that it was not sent. A reply the
user chooses in Autopilot's dialog is the user's own: it SHALL end the hold and
be sent.

#### Scenario: A reply lands during a hold

- **WHEN** Autopilot classifies a turn as one to continue and its agent is
  held
- **THEN** no prompt is sent, then or after release, and a notice says so

#### Scenario: A reply was already queued

- **WHEN** the user holds an agent in a turn whose queue contains an Autopilot
  reply
- **THEN** the reply leaves the queue without being sent, and a notice says so

#### Scenario: The user continues from the dialog

- **WHEN** the user chooses Yes, Continue in Autopilot's dialog for a held
  agent
- **THEN** the hold ends and the reply is sent

### Requirement: Another agent cannot close a held agent

`close-agent` SHALL fail, and remove nothing, when its target is held and the
caller created it. The message SHALL say that the user is reading the agent's
conversation and that the caller can try again after the user releases it.
Removal by the user SHALL NOT be blocked by a hold.

#### Scenario: The creator closes a held agent

- **WHEN** an agent calls `close-agent` on a held agent it created
- **THEN** the call fails with that message, and the agent, its conversation
  and its companions stay

#### Scenario: After release

- **WHEN** the user has released the agent and its creator calls `close-agent`
  again
- **THEN** the agent is closed

#### Scenario: The user removes a held agent

- **WHEN** the user removes a held agent from the sidebar
- **THEN** it is removed as usual

### Requirement: A hold is visible

While an agent is held, its sidebar row SHALL show a detail line saying so,
the compact sidebar SHALL say so in the row's tooltip, and its panel SHALL
show a strip above the composer with the number of messages waiting, whether a
restart is waiting, and a control that releases it. `list-agents` and
`describe-agents` SHALL report whether each agent is held.

#### Scenario: Releasing after scrolling away

- **WHEN** the response the hold was set from is out of view
- **THEN** the strip is in view, and its control releases the agent

#### Scenario: An orchestrator looks at an idle agent

- **WHEN** an agent calls `list-agents` while another is held
- **THEN** that agent's entry has `held` true
