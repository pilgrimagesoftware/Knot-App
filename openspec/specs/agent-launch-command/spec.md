# agent-launch-command Specification

## Purpose
Defines how the shell command that launches an agent in its terminal is
assembled from settings and per-agent-type rules: the base command and user
options, resume/fork arguments, MCP configuration and hook plugin injection,
inline registration arguments, the working-directory wrapper, the
`KNOT_AGENT_ID` environment variable, leading-space history suppression, the
shell-agent path, what the knot instructions given to an agent have to say,
and which channel of its adapter carries them.

## Requirements

### Requirement: Base command and user options

For a shell agent, the system SHALL start from the agent's configured custom
shell command, if any, and otherwise produce an empty agent command (a plain
interactive shell). This builder no longer applies to non-shell agent types,
which launch exclusively through the ACP adapter path.

#### Scenario: Missing command yields nothing

- **WHEN** a shell agent has no custom command configured
- **THEN** the built agent command is empty

### Requirement: Shell agent command

For a shell agent, the agent command SHALL be the agent's custom shell command
when set, otherwise empty (a plain interactive shell).

#### Scenario: Custom shell command

- **WHEN** a shell agent has a custom command `htop`
- **THEN** the built agent command is `htop`

### Requirement: ACP launch path
When an agent's type has a registered ACP adapter and the agent is in Panel
view mode, the system SHALL launch that adapter as a subprocess (the
adapter's declared command plus the agent's working directory) and connect
to it as an ACP client, instead of assembling a terminal shell command for
that agent. Terminal mode and agent types with no registered adapter SHALL
continue to use the existing terminal launch command exactly as today.

The adapter's declared command SHALL be resolved against a search path made
of the process's own `PATH` merged with the standard non-sandbox install
locations (`/opt/homebrew/bin`, `/usr/local/bin`, `~/.cargo/bin`,
`~/.local/bin`, `~/.npm-global/bin`), with the install locations appended
after the process `PATH` entries and only where the process `PATH` does not
already name them, so a registered adapter installed in one of those
locations SHALL launch even when the app was not launched from a shell.
`~`-prefixed locations SHALL be resolved against the `HOME` environment
variable. Install commands run for an adapter that declares an install
method SHALL run under the same merged search path. The search path SHALL be
split and joined with the platform's separator (`;` on Windows, whose entries
contain `:`), and on Windows a bare command SHALL resolve through `PATHEXT`,
so `npm` and an adapter's `.cmd` shim are found (#585, #602).

An adapter the system installs SHALL be installed into an npm prefix the
system owns, in the user's application-data directory, and never into the
package manager's global prefix, which may be owned by another user (#558).
That prefix's executables directory - `bin` on Unix, the prefix itself on
Windows, where npm writes its shims - SHALL come first on the merged search path, so
an installed or updated adapter is the one launched, while an adapter
installed elsewhere on the search path SHALL still launch without an
install. The system SHALL NOT elevate privileges to install. When the
package manager itself is not found, the error SHALL name it and say to
install it.

#### Scenario: Panel-mode agent with no adapter
- **WHEN** an agent is in Panel view mode but its agent type has no
  registered ACP adapter
- **THEN** the system SHALL fall back to the existing terminal launch command
  for that agent rather than failing to start

#### Scenario: Switching an agent to Panel mode after launch
- **WHEN** the user switches an already-running Terminal-mode agent to Panel
  mode
- **THEN** the system SHALL start a new ACP connection for that agent without
  restarting or otherwise disturbing its existing terminal process

#### Scenario: Adapter installed outside the launchd PATH
- **WHEN** the app was launched from Finder (so its `PATH` is
  `/usr/bin:/bin:/usr/sbin:/sbin`) and the agent's adapter is installed in
  `/opt/homebrew/bin` or another standard install location
- **THEN** the adapter subprocess SHALL start successfully instead of failing
  with a "not found" spawn error

#### Scenario: Adapter install command uses the merged path
- **WHEN** an adapter's binary is not found on the merged search path but the
  adapter declares an install method
- **THEN** the install command runs with the same merged search path, so a
  package manager itself installed in a standard location is found

#### Scenario: Global package prefix not writable
- **WHEN** an adapter's binary is not found and npm's global prefix is owned
  by root (a distribution's packaged Node.js)
- **THEN** the adapter is installed into the system's own prefix and the
  adapter subprocess starts from that prefix's `bin` directory

#### Scenario: Adapter already installed globally
- **WHEN** an adapter's binary is already on the merged search path outside
  the system's prefix
- **THEN** it launches from there and nothing is installed

#### Scenario: Package manager missing
- **WHEN** an adapter's binary is not found and `npm` is not on the merged
  search path
- **THEN** the connection fails with an error naming `npm` and saying to
  install Node.js, rather than a spawn error

### Requirement: Adapter-carried MCP and registration
For an agent launched via its ACP adapter, MCP server configuration and
knot's inline registration arguments (per `agent-launch-command`'s existing
per-agent-type rules) SHALL be passed to the adapter subprocess through its
own configuration mechanism (arguments or ACP session configuration),
producing the same effective MCP/registration behavior as the terminal
launch path for that agent type.

#### Scenario: MCP disabled
- **WHEN** the MCP server is disabled
- **THEN** an ACP-launched agent SHALL start with no MCP configuration and no
  registration arguments, matching the terminal launch path's behavior when
  MCP is disabled

### Requirement: Shell agent initialization wrapper

The final terminal command SHALL be `<space>cd -- "$KNOT_AGENT_FOLDER" && clear`
(a shell agent's custom command, if any, appended after `clear && `), with
`KNOT_AGENT_FOLDER` set to the folder in the terminal's environment. The
folder's name SHALL NOT appear in the typed line. The leading space
suppresses shell history. No `KNOT_AGENT_ID` is set (shell agents do not
register with MCP).

#### Scenario: Shell agent wrapper with no custom command

- **WHEN** a shell agent with no custom command is launched
- **THEN** the command is `cd -- "$KNOT_AGENT_FOLDER" && clear` (leading
  space) and sets no `KNOT_AGENT_ID`

#### Scenario: Shell agent wrapper with a custom command

- **WHEN** a shell agent has a custom command `htop`
- **THEN** the command is `cd -- "$KNOT_AGENT_FOLDER" && clear && htop`
  (leading space)

#### Scenario: A folder name with line-editing characters

- **WHEN** a shell agent's folder name holds `Ctrl-U`, a command and a
  carriage return
- **THEN** the shell starts in that folder and the command in its name does
  not run

### Requirement: Folder paths from tool calls hold no control characters

The `create-agent` (`repoPath`, `worktreePath`) and `create-worktree`
(`repoPath`, `path`) tools SHALL refuse a path containing an ASCII control
character (U+0000 to U+001F, U+007F) with an error naming the parameter,
before creating anything.

#### Scenario: A repoPath with a carriage return

- **WHEN** `create-agent` is called with a `repoPath` containing `\r`
- **THEN** the call fails with an error naming `repoPath` and no agent is
  created

### Requirement: MCP configuration for ACP-launched agents

The system SHALL configure MCP access for every ACP-launched (non-shell)
agent through the ACP protocol's own session-scoped mechanism (the
`session/new`/`session/load` request's MCP server parameters), naming the
knot HTTP MCP server and its URL, rather than through a CLI argument string
passed to the adapter subprocess. This SHALL apply uniformly across every
agent type with a registered ACP adapter, replacing the previous
per-type CLI-flag behavior, which never reached the subprocess correctly.

#### Scenario: ACP session carries MCP server config

- **WHEN** a non-shell agent with a registered ACP adapter is launched and
  the MCP server is enabled
- **THEN** its `session/new` (or `session/load`) request includes the knot
  MCP server's URL, and the agent can successfully call knot tools (e.g.
  `set-status`, `register-agent`) once the session starts

#### Scenario: MCP disabled omits ACP MCP config

- **WHEN** the MCP server is disabled
- **THEN** the ACP session request includes no MCP server configuration

### Requirement: Knot instructions given to a launched agent

Every launched agent SHALL be given a single block of knot instructions - on
the ACP path through its adapter's standing-instruction carrier (see
"Standing instructions through the agent's system channel"), and on the
shell-agent path in the deferred registration prompt - and that block SHALL
meet all of the following.

It SHALL state that the agent's current task outranks a request from a
teammate, and that such a request is queued work rather than an interrupt. An
instruction that tells an agent to take on what a teammate asks without saying
what becomes of the work in hand is what let seven agents preempt one another
into a standstill; the ordering is the fix, so it is the requirement.

It SHALL decide handoff by folder rather than by project, and SHALL say
explicitly that a folder the agent shares with a teammate is the agent's to
work in. A project-ownership test is undecidable in the workspace Knot is
built for - one project, many agents - because every agent is in that project.

It SHALL name the conditions under which the agent replies to a teammate, and
SHALL forbid opening a design debate, seeking consensus, and waiting for
approval before acting. Without a bound, an answered message is an invitation
to another one.

The knot agent ID it carries SHALL be the launched agent's own, on every
launch - fresh, resumed, forked, duplicated or restored - never one taken from
a conversation it resumes. On the ACP path the agent's MCP server URL SHALL
also name that ID (see `mcp-tools`' "A caller acts only as itself"), so a
session that reads another agent's ID from somewhere is refused rather than
acting as it.

It SHALL continue to carry the agent's knot agent ID verbatim, the name of the
MCP server the knot tools come from together with the reason that name
matters, the names `list-agents`, `send-message`, `broadcast-message` and
`set-status` each at the moment it is to be used, and the requirement to call
`set-status` before starting, on changing direction, and on finishing.

It SHALL be a single line. The shell-agent path types the prompt into a
terminal and then sends Return, so an embedded newline submits it
half-written.

It SHALL render in at most 1,000 characters. Every launched agent pays for
this text in its context window on every launch, so an instruction added here
is funded by compressing wording elsewhere, not by raising the ceiling.

#### Scenario: A teammate's request does not preempt the agent

- **WHEN** an agent is launched and reads its knot instructions
- **THEN** those instructions tell it to finish its current task before taking
  up a teammate's request, and describe that request as queued work rather
  than an interrupt

#### Scenario: A shared folder is the agent's to work in

- **WHEN** several agents are launched against the same folder
- **THEN** the knot instructions tell each of them that a folder shared with a
  teammate is theirs to work in, and reserve handing work over for a folder
  that is only the teammate's

#### Scenario: The reply loop is bounded

- **WHEN** an agent has been asked something by a teammate
- **THEN** its knot instructions name the conditions for replying and forbid
  opening a design debate, seeking consensus, or waiting for approval before
  acting

#### Scenario: The instructions stay within budget

- **WHEN** the knot instructions are rendered for any agent ID
- **THEN** the result is one line of at most 1,000 characters

#### Scenario: A resumed agent is given its own ID

- **WHEN** an agent is launched on a resumed conversation whose transcript
  names another agent's knot ID
- **THEN** its knot instructions and its MCP server URL carry its own ID

### Requirement: Standing instructions through the agent's system channel

An ACP-launched agent's standing instructions - its knot instructions and, when
it has one with instructions, its persona - SHALL reach it through the system
or developer-instruction channel of its adapter, chosen per agent type from a
closed set of carriers:

- `claude`: the object `{"append": <instructions>}` under `systemPrompt` in the
  session's `_meta` on `session/new` and `session/load`, merged with any other
  `_meta` the session opens with. The object form appends to the adapter's
  `claude_code` preset; a string there would replace it.
- `codex`: `developer_instructions` in the JSON object of the adapter
  subprocess's `CODEX_CONFIG` environment variable, which `codex-acp` sends as
  config overrides on both `thread/start` and `thread/resume`. A value the
  variable already has in Knot's environment SHALL be kept, with
  `developer_instructions` of its own placed ahead of Knot's.
- `opencode`: a per-agent file, at a stable path under the application's cache
  directory, named in the `instructions` array of the adapter subprocess's
  `OPENCODE_CONFIG_CONTENT` JSON, after any entries that variable already
  lists. The file SHALL be written before the adapter is spawned and never on
  the render path.
- Any other agent type: the first turn - the instructions lead the
  registration request on a fresh session, as before this requirement.

A carrier other than the first turn SHALL be applied on every launch, resumed
sessions included, because none of these adapters restores it from the
conversation's history. When such a session is fresh, its first turn SHALL be
the registration request alone. When the opencode file cannot be written, or
there is no cache directory to write it in, the instructions SHALL be sent on
the first turn instead.

The Swift app passed Codex its instructions as a `-c developer_instructions=`
argument to the Codex CLI. `codex-acp` spawns `codex app-server` without
passing its own arguments on, so that path does not reach Codex here.

#### Scenario: A fresh Claude session opens on the registration request

- **WHEN** a `claude` agent starts a fresh session
- **THEN** `session/new` carries the knot instructions and persona under
  `_meta.systemPrompt.append`, and the first user turn is the registration
  request alone

#### Scenario: A resumed session gets the instructions again

- **WHEN** a `claude`, `codex` or `opencode` agent resumes a prior session
- **THEN** its carrier delivers the standing instructions on that launch, and
  no registration turn is sent

#### Scenario: The user's own adapter configuration is kept

- **WHEN** Knot's environment already sets `CODEX_CONFIG` or
  `OPENCODE_CONFIG_CONTENT`
- **THEN** the adapter receives those settings with Knot's instructions merged
  in, not replaced by them

#### Scenario: An adapter with no known channel

- **WHEN** a `gemini` agent starts a fresh session
- **THEN** its first turn is the knot instructions and persona followed by the
  registration request

#### Scenario: The opencode file cannot be written

- **WHEN** an `opencode` agent's instructions file cannot be written
- **THEN** the adapter is not pointed at it, and the instructions lead the
  registration request on a fresh session instead

### Requirement: Startup prompt follows the initialization prompt

On a fresh session for an agent with a startup prompt that resolves to text
(see `prompt-library`), with its variables expanded for that agent at the
moment the session starts, the system SHALL send that text as a separate user
turn after the initialization prompt's turn. The initialization prompt - the
registration request, led by the knot instructions and persona only for an
adapter whose carrier is the first turn - SHALL be unchanged by the presence
of a startup prompt, and the startup prompt SHALL NOT be folded into it.

The startup prompt SHALL NOT be sent when a session is resumed or loaded,
when the user re-sends registration with Register Agent, or when the
initialization prompt is not sent at all.

On the ACP path the startup prompt SHALL enter the agent's prompt queue
behind the initialization turn, so it is delivered when that turn ends and
can be edited or deleted before then like any queued prompt (see
`queued-message-management`).

The expanded text SHALL be sent with its line breaks unchanged.

The startup prompt is delivered only on the ACP path. Every agent that runs
in a terminal is a `shell`-type agent - a non-shell agent always launches
through its ACP adapter, with no terminal fallback - and a `shell`-type agent
carries no startup prompt (see `agent-editor-ui` - Startup prompt control).

The Swift app sends only the registration prompt; the startup prompt is new
to the Rust port.

#### Scenario: Fresh ACP session sends both turns in order

- **WHEN** an ACP agent with a startup prompt starts a fresh session
- **THEN** the initialization prompt is sent first, and the startup prompt is
  sent once that turn has ended, as its own user message

#### Scenario: The startup prompt is expanded for the agent

- **WHEN** an agent named "Knot 3" whose startup prompt is `I am
  {{agent.name}}` starts a fresh session
- **THEN** the startup prompt sent is `I am Knot 3`

#### Scenario: Resumed session sends neither

- **WHEN** an agent with a startup prompt resumes a prior conversation
- **THEN** neither the initialization prompt nor the startup prompt is sent

#### Scenario: Restart with New Conversation sends it again

- **WHEN** the user restarts an agent with a startup prompt using Restart
  with New Conversation
- **THEN** the new session receives the initialization prompt and then the
  startup prompt

#### Scenario: Register Agent does not resend it

- **WHEN** the user selects Register Agent on an agent with a startup prompt
- **THEN** only the registration prompt is sent

#### Scenario: Line breaks are kept

- **WHEN** an agent's startup prompt has two lines
- **THEN** the turn it is sent as holds both lines, the break between them
  intact

### Requirement: Resume is decided by the connected adapter

When a Panel-mode agent has a prior session to continue, the system SHALL ask
its adapter for `session/load` only if the adapter's `initialize` response
advertises `loadSession`. The adapter registry's resume flag says which agent
types Knot tries to resume and reports the `resume` capability tag for. It
SHALL NOT be what decides whether a connected adapter is asked, so an adapter
version that predates loading is never sent a request it cannot answer.

Whether the session *resumed* SHALL be taken from the outcome of the connection,
not from whether a prior session was named:

- When `session/load` succeeds, the session is resumed. The agent is already
  registered, and neither the registration prompt nor the startup prompt SHALL
  be sent.
- When the adapter does not advertise `loadSession`, or refuses the load, the
  system opens a fresh session with `session/new`. That session SHALL be sent
  the registration prompt, and the startup prompt behind it, as any fresh
  session is.

Either way, the session id the connection ends with SHALL be the one persisted
for the next launch.

The standing instructions and persona reach the agent through its carrier on
every launch, resumed or not (see "Standing instructions through the agent's
system channel"). For `codex` that is `CODEX_CONFIG`, which `codex-acp`
re-applies on the resumed thread.

`codex` SHALL be resume-capable in the registry. `codex-acp` 2.0.0 advertises
`loadSession`, resumes the Codex thread on `session/load`, and replays its
history. Before this requirement `codex` was marked unsupported, and no Codex
conversation survived a restart.

#### Scenario: A Codex agent resumes its conversation

- **WHEN** a `codex` agent with a saved session is relaunched and its adapter
  advertises `loadSession`
- **THEN** the session is loaded, the prior conversation is shown, no
  registration or startup prompt is sent, and the agent's knot instructions and
  persona are still in effect through `CODEX_CONFIG`

#### Scenario: An adapter that cannot load starts fresh and registers

- **WHEN** an agent with a saved session is relaunched and its adapter does not
  advertise `loadSession`
- **THEN** no `session/load` is sent, a fresh session opens, and it is sent the
  registration prompt

#### Scenario: A refused load starts fresh and registers

- **WHEN** an agent with a saved session is relaunched, its adapter advertises
  `loadSession`, and the load is refused
- **THEN** a fresh session opens, it is sent the registration prompt, and its
  id is persisted in place of the refused one

### Requirement: User options for an ACP-launched agent

For a Claude agent launched through its ACP adapter, the system SHALL pass the
options set for the `claude` type in Settings - Coding - Agent Options to the
adapter's session, as `_meta.claudeCode.options.extraArgs` on `session/new` and
`session/load`. Options SHALL be split into words as a shell would, honoring
quotes. A word `--name=value`, or `--name` followed by a word that does not
start with `-`, SHALL be forwarded as `name` with that value; a `--name` with
no value SHALL be forwarded as a bare flag.

`--dangerously-skip-permissions` SHALL instead select the adapter's
`bypassPermissions` mode, and `--permission-mode <mode>` the mode it names in
any spelling Claude Code accepts, once the session opens. That mode SHALL win
over a persisted session mode and over a mode set in Claude's settings files,
and SHALL NOT be requested when the adapter does not offer it.

Flags the adapter passes itself to drive the session, short flags, stray words,
and all the options when their quoting is unbalanced SHALL NOT be forwarded,
and the system SHALL log what it did not forward. Options for agent types whose
adapter has no confirmed way to take them SHALL NOT be forwarded and SHALL be
logged the same way.

When the adapter refuses the session with an error carrying details, the
failure the panel shows SHALL include those details.

#### Scenario: Extra flags reach the agent

- **WHEN** the Claude options are `--remote-control --add-dir /tmp/x`
- **THEN** the session opens with `extraArgs` `{"remote-control": null, "add-dir": "/tmp/x"}`

#### Scenario: Skipping permissions selects bypass

- **WHEN** the Claude options include `--dangerously-skip-permissions` and the
  adapter offers `bypassPermissions`
- **THEN** the session is moved to `bypassPermissions` after it opens, even if
  the agent's persisted mode is another one

#### Scenario: Adapter-owned flags are dropped

- **WHEN** the Claude options include `--output-format text`
- **THEN** it is not forwarded, and is logged as not passed to the adapter

#### Scenario: No options

- **WHEN** no options are set for the Claude type
- **THEN** the session opens with no `_meta`

#### Scenario: A mistyped option names itself

- **WHEN** an option is one `claude` does not know and the adapter fails the
  session
- **THEN** the panel's error includes the CLI's message naming the option

### Requirement: User options for the other ACP-launched agents

For a Codex, OpenCode or Gemini agent, the system SHALL pass the options set
for its type in Settings - Coding - Agent Options to its ACP adapter, split
into words as a shell would, as follows. Only the flags listed for a type
SHALL be forwarded, each in its long or one-letter form, with a value given
either after `=` or as the next word that does not start with `-`.

- Codex: SHALL set each `-c`/`--config` `key=value` as that key, a dotted key
  naming nested tables, with the value read as JSON where it parses and as a
  string otherwise; `-m`/`--model` as `model`; `-p`/`--profile` as `profile`;
  and `--enable <name>` / `--disable <name>` as `features.<name>` set to true
  or false. These SHALL go into the JSON object of the adapter subprocess's
  `CODEX_CONFIG`, with nested tables merged into what that variable already
  holds.
- OpenCode: SHALL set `-m`/`--model` as `model` and `--agent` as
  `default_agent` in the adapter subprocess's `OPENCODE_CONFIG_CONTENT`, and
  SHALL pass `--print-logs`, `--log-level <level>` and `--pure` on the `opencode
  acp` command line.
- Gemini: SHALL append `--model`, `--sandbox`, `--yolo`, `--approval-mode`,
  `--policy`, `--admin-policy`, `--allowed-mcp-server-names`,
  `--allowed-tools`, `--extensions`, `--include-directories`, `--raw-output`
  and `--accept-raw-output-risk` to the adapter's command line under their long
  names.

The options SHALL override the value the environment variable has in Knot's
own environment, and the standing instructions SHALL be merged in after them
(see "Standing instructions through the agent's system channel"), so that no
option removes or replaces them. The variable SHALL still be set, with the
options, when the instructions fall back to the first turn.

A flag not listed for the type, together with the word after it when that word
is not a flag; a listed flag that needs a value and has none; a stray word; all
the options when their quoting is unbalanced; and every option for Copilot,
whose adapter has no confirmed way to take them, SHALL NOT be forwarded, and
the system SHALL log what it did not forward.

#### Scenario: Codex options become config overrides

- **WHEN** the Codex options are `-m o3 -c features.web_search=true`
- **THEN** the adapter starts with `CODEX_CONFIG` holding `model` `o3`,
  `features.web_search` `true` and the knot's `developer_instructions`

#### Scenario: An option cannot displace the instructions

- **WHEN** the Codex options include `-c developer_instructions=Mine`
- **THEN** `developer_instructions` holds `Mine` followed by the knot
  instructions

#### Scenario: OpenCode starts in the chosen agent

- **WHEN** the OpenCode options are `--agent plan --print-logs`
- **THEN** `OPENCODE_CONFIG_CONTENT` sets `default_agent` to `plan` and the
  adapter runs as `opencode acp --print-logs`

#### Scenario: A Gemini flag that would end the ACP session is dropped

- **WHEN** the Gemini options are `-p hello --model gemini-2.5-pro`
- **THEN** the adapter runs as `gemini --acp --skip-trust --model
  gemini-2.5-pro`, and `-p hello` is logged as not passed

#### Scenario: Copilot options are not forwarded

- **WHEN** options are set for the Copilot type
- **THEN** none are passed to its adapter, and all are logged as not passed
