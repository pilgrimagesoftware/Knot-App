# agent-mcp-status Specification

## Purpose
Makes the MCP servers behind a Panel-mode agent visible and actionable from
that agent's own pane: which servers its configuration defines, which of them
are connected and which need authentication or have failed, and a way to reach
the agent's own remedy without leaving Knot. The Swift reference app has no
equivalent — it showed only Knot's own MCP server and its install command —
so this is new behavior in the Rust port rather than a transcription.

## Requirements

### Requirement: A Panel-mode agent's pane exposes an MCP servers section

An agent shown in Panel mode SHALL expose an MCP servers section in its own
pane, collapsible, independent of the processes section and of any other
disclosure state. An agent shown in Terminal mode SHALL NOT expose the
section: the agent's own MCP command is reachable by typing it into that
agent's terminal.
An artifact panel open beside the agent's pane SHALL NOT hide the section; the
section SHALL be absent only while that panel is expanded to hold the content
area, when the agent's pane itself is not on screen.

#### Scenario: Panel-mode agent has the section

- **WHEN** an agent whose view mode is Panel is shown
- **THEN** its pane includes an MCP servers section

#### Scenario: Terminal-mode agent does not

- **WHEN** an agent whose view mode is Terminal is shown
- **THEN** its pane includes no MCP servers section

#### Scenario: An artifact panel beside the pane

- **WHEN** a Panel-mode agent has a markdown file open in its artifact panel,
  not expanded
- **THEN** its pane still includes the MCP servers section, and expanding the
  panel removes it until the panel is collapsed again

#### Scenario: Switching view mode

- **WHEN** a Panel-mode agent is switched to Terminal mode
- **THEN** the MCP servers section is no longer shown, and any probe in
  flight for that agent is abandoned rather than reported

### Requirement: The section lists both Knot's server and the agent's own

The expanded section SHALL list, as rows of one list, Knot's own MCP server
and every MCP server the agent's own configuration defines. Each row SHALL
carry the server's name, its transport, and its state. Knot's own server's
state SHALL come from Knot's supervision of that server, not from probing the
agent; the agent's servers' states SHALL come from the probe.

Knot's own server SHALL appear in the list whenever it is configured to run,
including when it is disabled or has failed to start, and SHALL be
identifiable as Knot's own rather than one of the agent's.

#### Scenario: Both sources appear

- **WHEN** the section is expanded for an agent whose configuration defines
  two MCP servers and Knot's MCP server is running
- **THEN** the list holds three rows: Knot's server reported as running, and
  the agent's two servers with the states the probe found

#### Scenario: Knot's server is disabled

- **WHEN** the MCP server is disabled in settings and the section is expanded
- **THEN** Knot's own row is present and reports the disabled state, rather
  than being omitted

#### Scenario: Knot's state does not wait on the probe

- **WHEN** the probe has not yet completed
- **THEN** Knot's own row already shows its current state

### Requirement: Knot's server appears once even when the agent also configures it

A user may register Knot's MCP server in an agent's own configuration as well
as receiving it through the session Knot opens. When the probe reports a
server that is Knot's own, the system SHALL show one row for it, not two, and
that row SHALL carry the state Knot's own supervision reports. The row SHALL
say that the agent configures it independently, because that copy outlives
the session Knot controls and is the user's to remove.

The copy's own state SHALL NOT be dropped by folding it in (#549). When the
probe reports the copy in a state that needs attention, Knot's row SHALL show
that state and why it matters: the copy has no credential for Knot's local
endpoint, so it cannot sign in, and every other session of the same CLI keeps
retrying it. Whether a copy needs attention SHALL be decided by the same rule
the collapsed header uses, so the header names a copy exactly when Knot's row
shows it asking.

For an agent whose CLI has a scoped remove command the system knows (Claude
Code's `mcp remove --scope`), and when the scopes defining the copy are
known, Knot's row SHALL offer to remove a copy that needs attention. The
system SHALL ask for confirmation first, naming the command, then run that
command once per scope defining the copy, with the probe's own program,
folder and environment, and then probe again so the section shows the result.
Each scope's removal SHALL run whatever happened in the others, so a failure
in one scope never leaves the copy in another behind. Knot's row SHALL name
each scope whose removal failed, and why, beside the fresh listing, until the
next removal is asked for or a listing no longer holds the copy.

Identity SHALL be decided by what the server points at, not by its name
alone: a differently-named entry addressing Knot's own MCP endpoint is the
same server, and a same-named entry addressing something else is not.

#### Scenario: Registered in both places

- **WHEN** the agent's configuration defines a server addressing Knot's own
  MCP endpoint
- **THEN** the list holds a single row for Knot's server, showing the state
  Knot reports, and noting that the agent configures it independently

#### Scenario: The agent's copy cannot sign in

- **WHEN** the agent's configuration defines a server addressing Knot's own
  MCP endpoint, and the probe reports it as needing authentication
- **THEN** Knot's row shows that the copy needs authentication and why, the
  collapsed header names it as needing attention, and the row offers to
  remove it from the scopes it was found in

#### Scenario: Removing the agent's copy

- **WHEN** the user confirms removing the copy
- **THEN** the agent's CLI removes it from each scope defining it, the section
  probes again, and the copy no longer appears

#### Scenario: One scope's removal fails

- **WHEN** the user confirms removing a copy defined in the project and the
  user scopes, and the project scope's removal fails
- **THEN** the user scope's removal still runs, the section probes again, and
  Knot's row names the project scope as not removed, with the reason

#### Scenario: The agent's copy connects

- **WHEN** the agent's configuration defines a server addressing Knot's own
  MCP endpoint, and the probe reports it connected
- **THEN** Knot's row only notes that the agent configures it independently,
  and the collapsed header names nothing

#### Scenario: A different server under the same name

- **WHEN** the agent's configuration defines a server named like Knot's but
  addressing a different endpoint
- **THEN** it is listed as one of the agent's own servers, separately from
  Knot's row

### Requirement: Server state is a closed vocabulary

A server's state SHALL be one of a fixed set — connected, needs
authentication, pending approval, disabled, failed, unknown — with no
open-ended fallback value. A probe result the system cannot classify SHALL
map to unknown rather than to connected or to a passed-through string.

Pending approval and disabled are states the agent's own tooling reports for
a server it is deliberately not connecting to. They SHALL be distinct from
failed: nothing is broken, and the remedy is the user's decision rather than
a repair.

#### Scenario: An unclassifiable result is unknown

- **WHEN** the probe reports a server in terms the system does not recognize
- **THEN** that server's state is unknown

#### Scenario: Needing authentication is distinct from failing

- **WHEN** the probe reports one server as requiring authentication and
  another as failing to connect
- **THEN** the two rows show distinct states, and the one requiring
  authentication is not described as failed

#### Scenario: An unapproved server is not a failed one

- **WHEN** the probe reports a server as awaiting the user's approval, and
  another as disabled for this project
- **THEN** those rows report pending approval and disabled respectively, and
  neither is reported as failed

### Requirement: The collapsed section names what needs attention

Collapsed, the section's header SHALL say how many of the agent's servers
need attention — that is, are in the needs-authentication or failed state and
have not been dismissed by the user — and SHALL name them, up to a bounded
number, with a remainder counting those the names do not cover. When nothing needs attention, the header SHALL say
so in terms of the servers it knows about rather than showing a bare count or
an empty label. Expanded, the header SHALL count the rows listed below it.

#### Scenario: Something needs attention

- **WHEN** the section is collapsed and two of the agent's four servers need
  authentication
- **THEN** the header names those two servers as needing attention

#### Scenario: Nothing needs attention

- **WHEN** the section is collapsed and every known server is connected
- **THEN** the header says every server is connected, and names none

#### Scenario: Expanded counts

- **WHEN** the section is expanded
- **THEN** the header counts the rows shown

#### Scenario: A dismissed server does not need attention

- **WHEN** the section is collapsed and two of the agent's servers need
  authentication, one of which the user has dismissed
- **THEN** the header names only the other as needing attention

#### Scenario: The header and the rows agree

- **WHEN** the header names a server as needing attention
- **THEN** a row of the expanded section shows that server asking for
  attention - its own row, or, for a copy of Knot's own server, Knot's row

### Requirement: Not knowing is distinguished from knowing there are none

For an agent whose type the system has no way to interrogate, the section
SHALL report that it cannot determine the agent's MCP servers, and SHALL NOT
report that the agent has none. An empty list SHALL be shown only when a
probe completed and found no servers configured.

#### Scenario: An agent type with no MCP command

- **WHEN** the section is shown for an agent of a type the system has no MCP
  list command for
- **THEN** the section reports that it cannot determine that agent's MCP
  servers, and still shows Knot's own server row

#### Scenario: An agent with no servers configured

- **WHEN** a probe completes and the agent's configuration defines no MCP
  servers
- **THEN** the section reports that the agent has no MCP servers configured

### Requirement: A failed probe is reported rather than shown as emptiness

A probe that cannot run or does not complete — the agent type's command is
not on `PATH`, the command exits with an error, or it exceeds a bounded
timeout — SHALL leave the section reporting that state, naming what failed.
It SHALL NOT be reported as an agent with no servers, and SHALL NOT leave the
section reporting that a probe is still in progress.

#### Scenario: The command is missing

- **WHEN** the agent type's MCP list command is not found on `PATH`
- **THEN** the section reports that the command could not be run, naming it

#### Scenario: The probe times out

- **WHEN** a probe exceeds its timeout
- **THEN** the probe is abandoned, the section reports the timeout, and the
  section does not remain in the in-progress state

#### Scenario: A failed probe does not discard what was known

- **WHEN** a probe fails after an earlier probe succeeded
- **THEN** the rows from the earlier probe remain shown, marked with when
  they were taken, alongside the report of the failure

### Requirement: Probing is bounded and runs off the render path

A probe for an agent SHALL run only while that agent is running and its pane
is shown, and SHALL run on completion of none of the render path's work: no
probe SHALL be started, awaited or read synchronously while a frame is being
produced. A probe's result SHALL reach a rendered frame — a result that
lands between frames SHALL cause a repaint rather than waiting for an
unrelated one.

Probing SHALL NOT run on a fixed fast interval. A probe SHALL be started
when the section first becomes visible for a running agent, when the user
invokes the section's refresh action, and after a delegated action's terminal
exits. At most one probe per agent SHALL be in flight at a time; a request
made while one is in flight SHALL be ignored rather than queued.

#### Scenario: A hidden pane does not probe

- **WHEN** an agent's pane is not shown
- **THEN** no probe runs for that agent

#### Scenario: A stopped agent does not probe

- **WHEN** an agent is not running
- **THEN** no probe runs for it, and the section reports that its state is
  not known for a stopped agent

#### Scenario: Refresh re-probes

- **WHEN** the user invokes the section's refresh action
- **THEN** a probe runs and the section shows its result

#### Scenario: Concurrent refreshes collapse

- **WHEN** the user invokes refresh while a probe for that agent is already
  in flight
- **THEN** no second probe is started and the in-flight one's result is shown

#### Scenario: A result lands on a frame

- **WHEN** a probe completes while no other repaint is pending
- **THEN** the section redraws with the new rows

### Requirement: The section says when its rows were taken

The section SHALL show, alongside the agent's rows, when the probe that
produced them ran. It SHALL NOT present those rows as the running agent's
live session state.

#### Scenario: Rows carry their age

- **WHEN** the section shows rows from a probe that completed earlier
- **THEN** the section shows when that probe ran

### Requirement: A row identifies its server without spilling its command

A row SHALL identify its server by name and transport. Where the server is
reached by a command, the row SHALL NOT render that command in full — a
stdio server's command line is unbounded and routinely runs to thousands of
characters. The row SHALL show a bounded identifier and SHALL make the full
value reachable on demand.

#### Scenario: A long stdio command is not rendered in the row

- **WHEN** a server is reached by a command line longer than the row can
  hold
- **THEN** the row shows a bounded identifier for it, and the row's height is
  unaffected by the command's length

#### Scenario: The full value stays reachable

- **WHEN** the user asks for a row's full target
- **THEN** the system makes the complete command or URL available

### Requirement: A server needing attention delegates to the agent's own flow

A row for one of the agent's servers in the needs-authentication, failed,
pending-approval or disabled state SHALL offer an action that hands the user
that agent type's own MCP flow. The system SHALL open a terminal in the
agent's working directory and enter that agent type's MCP command into it,
leaving the user in that flow.

Where the agent type offers a command that addresses one named server
directly, the action SHALL use it, naming the server on the row. Where it
offers only an interactive flow, the action SHALL enter whatever reaches that
flow for the type. Either way the user completes the flow themselves: the
system SHALL NOT perform authentication, SHALL NOT store credentials, and
SHALL NOT disturb the agent's ACP session.

When that terminal exits, the system SHALL probe again so the section
reflects whatever the user did.

A row in the connected or unknown state SHALL NOT offer the action, and
neither SHALL a row for an agent of a type with no MCP command.

Repeating the action for the same agent and server SHALL show the terminal
already opened for them rather than open another. The action SHALL show and
start its terminal whatever the agent's activation mode.

That terminal SHALL be recognisable as a handover terminal after a restart. One
left by an earlier run SHALL NOT be restored, and one left by a window that
closed SHALL be removed when that workspace's window opens again, before
anything starts.

#### Scenario: Delegating for a server needing authentication

- **WHEN** the user invokes the action on a row reporting that the server
  needs authentication
- **THEN** a terminal opens in the agent's working directory with that agent
  type's MCP management command entered, and the agent's ACP session is
  unaffected

#### Scenario: A type with a per-server command uses it

- **WHEN** the user invokes the action on a row of an agent whose type offers
  a command addressing one named server
- **THEN** the terminal receives that command with the row's server named,
  rather than an interactive flow the user must navigate

#### Scenario: The section catches up afterwards

- **WHEN** the terminal opened by the action exits
- **THEN** a probe runs and the section shows its result

#### Scenario: A connected server offers no action

- **WHEN** a row reports its server as connected
- **THEN** that row offers no delegated action

#### Scenario: Repeating the action reuses the terminal

- **WHEN** the user invokes the action twice on the same server's row
- **THEN** one terminal exists for that agent and server, and the second
  invocation shows it

#### Scenario: A passive agent's terminal still runs

- **WHEN** the user invokes the action on a row of a passive agent that is not
  running
- **THEN** the terminal is shown and its flow starts

#### Scenario: A leftover terminal is not restored

- **WHEN** Knot starts with a saved handover terminal from an earlier run
- **THEN** the terminal is not restored, and the agent and its other companions
  are

#### Scenario: A closed window's terminal is removed when it reopens

- **WHEN** a workspace window opens with a handover terminal in its workspace
- **THEN** the terminal is removed before any session starts

### Requirement: Knot's own server row offers no delegated action

The row for Knot's own MCP server SHALL offer no delegated action. Its
lifecycle is Knot's own: it is supervised and restarted by Knot, and its
configuration is the settings window's MCP tab. Removing a copy of it from
the agent's configuration is not a delegated action on Knot's server; it is
governed by "Knot's server appears once even when the agent also configures
it".

#### Scenario: Knot's row has no action

- **WHEN** Knot's own MCP server is in any state, including failed
- **THEN** its row offers no delegated action

### Requirement: The section never writes the agent's MCP configuration

The system SHALL NOT create, modify or delete any MCP server entry in any
agent's configuration, with one exception: the confirmed removal of a copy of
Knot's own server, as "Knot's server appears once even when the agent also
configures it" describes. Every other command it runs on the agent's behalf
SHALL be one that reads state; every other change to that configuration SHALL
happen in the delegated flow, under the user's own hands.

#### Scenario: Probing does not mutate

- **WHEN** a probe runs for an agent
- **THEN** that agent's MCP configuration is unchanged

### Requirement: A server's tools can be listed on demand

Each row SHALL carry a control that opens and shuts a list of the tools that
server provides, each by name with its description, in the order the server
lists them. Nothing SHALL be fetched until the user opens a row, and a list
SHALL be cut at a fixed number of tools. A new probe SHALL clear every list
and shut every open row, since a list is only as current as the rows it was
opened from. Opening a row whose listing failed SHALL list it again.

Knot's own row SHALL list Knot's tools from its catalog, without a request,
while Knot's server is running. Another server SHALL be asked with the MCP
`initialize` and `tools/list` requests, and nothing else - no tool SHALL be
called - and only when the probe reported it connected or could not tell:

- An HTTP server SHALL be asked without any credential. One answering that it
  wants sign-in SHALL be reported as such; the sign-in belongs to the agent.
- A stdio server SHALL be started only with an exact launch - program,
  arguments and environment as separate values - in the directory that names
  or else the agent's folder, and SHALL be stopped - with every process it
  started - as soon as the listing ends. The launch SHALL come from the
  agent's listing when it gives separate values. When the listing gives the
  command only as one line, the launch MAY be recovered from the agent's own
  configuration files, read only, and only from an entry of the same name
  whose program and arguments joined with spaces are exactly the listed line.
  Every such entry across the agent's configuration scopes SHALL agree
  exactly, environment and directory included. Any such entry containing a
  `$` placeholder, and any same-named entry that cannot be read as an entry,
  SHALL prevent recovery rather than being skipped. Otherwise nothing is
  recovered. Configuration Knot does not read - managed or enterprise MCP
  policy, and servers contributed by agent plugins or extensions - takes no
  part in that agreement, and a server known only from there recovers no
  launch. A command line SHALL NOT be split into a guess, and credentials in
  that configuration SHALL NOT be read. A server with no exact launch SHALL
  say its tools cannot be listed.
- A server that is disabled, awaiting approval, needing sign-in or failed
  SHALL NOT be contacted, and the row SHALL say why.

A listing SHALL run off the render path, SHALL be bounded by a timeout, and
at most one per row SHALL be in flight. While it runs the row SHALL say so,
and a failure SHALL be shown in words rather than as an empty list.

#### Scenario: Knot's own tools

- **WHEN** the user opens Knot's row while Knot's server is running
- **THEN** the row lists Knot's tools, each with its description, without
  contacting any server

#### Scenario: An HTTP server's tools

- **WHEN** the user opens the row of a connected HTTP server that needs no
  sign-in
- **THEN** the row says it is listing, then lists that server's tools

#### Scenario: A server that wants sign-in

- **WHEN** the user opens the row of a connected HTTP server that answers
  HTTP 401
- **THEN** the row says the tools could not be listed because the server
  needs sign-in, and no credential is sent or stored

#### Scenario: A stdio server listed only as text

- **WHEN** a Claude Code agent lists a stdio server as
  `node index.js --root /tmp/a b`, and its user configuration holds that
  server as `node` with arguments `index.js`, `--root`, `/tmp/a b`
- **THEN** opening the row starts `node` with exactly those three arguments
  and lists its tools

#### Scenario: Configuration that does not confirm the line

- **WHEN** a stdio server's listed line matches no same-named configuration
  entry, or two matching entries differ, or a matching entry holds a `$`
  placeholder while another does not, or a same-named entry cannot be read
- **THEN** no process is started, and the row says why its tools cannot be
  listed

#### Scenario: A disabled server

- **WHEN** the user opens the row of a disabled server
- **THEN** the server is not contacted, and the row says tools are listed only
  for a server the agent is connected to

### Requirement: A server the user does not use can be dismissed

An agent's account can offer servers the user never set up, each reported as
needing authentication. The user SHALL be able to dismiss an agent's own
server that needs attention, and to bring a dismissed server back. Dismissal
SHALL be kept by server name as a preference, across agents and launches. A
dismissed server that is not connected SHALL be listed after the others under
a heading saying it is not connected, drawn without its fix action. Knot's own
server SHALL NOT be dismissable.

#### Scenario: Dismissing an unused connector

- **WHEN** the user dismisses a server that needs authentication
- **THEN** it moves below the other servers under the not-connected heading,
  and it no longer counts as needing attention

#### Scenario: Bringing a server back

- **WHEN** the user brings a dismissed server back
- **THEN** it is listed with the others again, and counts as needing
  attention if its state does

#### Scenario: Dismissal outlives the window

- **WHEN** the user dismisses a server and Knot is restarted
- **THEN** that server is still dismissed, in every agent that reports it

### Requirement: A dismissal ends when the server connects

A dismissal SHALL last only until the server is reported connected, by any
agent's probe. Then it SHALL be cleared and saved, so a server that later
lapses or fails needs attention again.

#### Scenario: A dismissed server that connects

- **WHEN** a server the user dismissed is reported as connected
- **THEN** it is listed with the others, as connected, rather than under the
  not-connected heading, and it is no longer dismissed

#### Scenario: A dismissed server that connects and later fails needs attention again

- **WHEN** a server the user dismissed is reported connected, and a later probe
  reports it needing authentication or failed
- **THEN** it is listed with the others and counts as needing attention
