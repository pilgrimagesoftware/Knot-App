---
title: Agents
version: latest
permalink: /latest/agents/
---

# Agents

An agent is one coding CLI running in its own pane, bound to a working folder. Knot launches it,
gives you a conversation view, and connects it to Knot's tooling so it can work alongside the other
agents in its [workspace]({{ '/latest/workspaces/' | relative_url }}). See [Coordination]({{ '/latest/coordination/' | relative_url }}) for how agents message one another.

## Add an agent

Open the agent editor from the sidebar's new-agent control, the sidebar background menu's New Agent,
or a row's Edit Agent…. Its fields are the agent's name and avatar, then the folder it works in,
then its agent type (default `claude`), shell command (only meaningful for a `shell` agent),
persona, activation mode, registry metadata (a one-line description, capability tags, and a cost
tier of `low`, `medium`, or `high`, default `medium`), and a startup prompt. The folder is required
and must be an existing directory, and the primary action stays disabled until a name and an
existing folder are both present.

Choosing a folder while the name field is empty fills the name with the folder's last path component
(`/Users/dana/code/widget` becomes `widget`), leaving it editable; a name you typed is never
replaced.

Activation mode is `passive` by default or `active`. A `passive` agent starts the first time you
select it and then keeps running; an `active` agent starts with its workspace. A new agent is
selected when you create it, but creating a `passive` agent doesn't start it: it stays stopped
until you click it or another agent messages it. Changing the mode never restarts, starts, or
stops the agent.

For every type except `shell`, the Startup Prompt control offers None (the default), a [prompt library]({{ '/latest/personas-prompts/' | relative_url }}) prompt by name, or Custom text. It is sent as its own turn after the agent registers,
on a fresh conversation and never on a resumed one, and changing it does not restart the agent.

## Agent types

| Type | Launch | View |
|---|---|---|
| `claude` | Claude Code through its ACP adapter | Panel |
| `codex` | Codex through its ACP adapter | Panel |
| `opencode` | OpenCode through its ACP adapter | Panel |
| `gemini` | Gemini through its ACP adapter | Panel |
| `copilot` | GitHub Copilot through its ACP adapter | Panel |
| `antigravity` | Google Antigravity through `agy acp --process-per-session` (sign in once with `agy acp --login`) | Panel |
| `shell` | A terminal shell in the agent's folder | Terminal |

The type fixes how the agent launches and which view it gets. A non-shell agent always launches
through its adapter and shows the conversation panel, with no Terminal toggle; a shell agent always
launches a terminal. The adapter starts in the agent's folder, connects to Knot's tool server, and
is sent a registration request and any startup prompt; a shell agent's terminal changes to the
folder, clears the screen, then runs its custom shell command when set, and does not register.
Per-CLI flags are set under [Settings]({{ '/latest/settings/' | relative_url }}) - Coding - Agent Options and documented in [Agent CLI arguments]({{ '/latest/reference/agent-cli-arguments/' | relative_url }}); shell behaviour is in [Agent shells]({{ '/latest/reference/agent-shells/' | relative_url }}).

## Agent lifecycle

Creating an agent gives it a fresh identity and appends it to the agent list and its workspace.
Selecting a passive agent starts it. Renaming an agent, or changing its avatar, description,
capabilities, cost tier, or startup prompt, does not restart it.

Restart Agent and the sidebar's Restart All ask for confirmation, name whether the conversation is
kept, then restart the agent with its id preserved and its state reset to Idle. With Restore
conversation on launch enabled it reloads the conversation it had, and Restart with New Conversation
starts fresh instead; disabled, Restart always starts fresh. Changing an agent's folder, type, or persona also
restarts it fresh. An agent can be resumed into a prior conversation, which reloads it rather than
starting fresh.

Deactivate stops a running agent without removing it: its session is torn down and its pane shows it
stopped, while the agent keeps its name, folder, position, persona, and activation mode. It then
stays stopped, except that selecting it or a direct message from another agent starts it again.
With Restore conversation on launch enabled, that start resumes its conversation; Deactivate with
New Session asks for confirmation, stops the agent the same way and forgets its conversation, so
the next start is a new session.
Remove Agent and Close All ask for confirmation, then remove the agents and any companions they own,
unregister them, and tear down their sessions. Save to Bench stores an agent as a reusable template;
Bench Agent… saves it and then closes it. Deactivate All stops every running agent, and a shell
agent is removed on its own when its terminal process exits.

## Scheduled starts and idle shutdown

An agent with a startup prompt can start on its own. In the agent editor, set **Schedule** to a
preset (every day, weekdays, chosen days, or every N hours) or to a five-field cron expression, and
the editor shows when it next runs. When a run comes due, Knot opens the workspace window if it is
closed, without pulling you out of another app, and starts the agent in a new conversation, so its
startup prompt runs from a clean context.

| Schedule | Runs |
| --- | --- |
| Every day, 09:00 | 09:00 each day |
| Weekdays, 08:30 | 08:30 Monday to Friday |
| Every 5 hours | 00:00, 05:00, 10:00, 15:00, 20:00, then 00:00 again |
| Cron `30 8 * * 1-5` | 08:30 Monday to Friday |
| Cron `0 */2 * * *` | Every two hours, on the hour |

Times are in the Mac's local time zone. A run at a time skipped by a daylight-saving change runs at
the first valid time after it, and a time that happens twice runs once.

Schedules run only while Knot is running. A run missed by up to 10 minutes, because the Mac was
asleep or Knot was still launching, runs once when Knot notices; an older one is skipped and the
sidebar shows it as missed for an hour. A scheduled agent's row shows its next run.

A run never interrupts work. It is skipped, and the sidebar shows why for an hour, when:

- **A turn is in progress**, including one waiting on a permission request or a question card. The
  conversation notes "Scheduled start at 8:00 skipped: a turn was in progress".
- **The session was used recently**: it started, or finished a turn, in the 30 minutes before the run.
  Say you start the agent by hand at 7:53 for an 8:00 schedule. The run leaves the conversation
  you're working in alone, and notes "skipped: session active since 7:57". A session idle for longer
  is restarted as scheduled, and so is one whose agent process has exited.
- **A prompt is queued, or it owes another agent a reply.**

**When idle** stops an agent that has done nothing for a while. Set a default in Settings >
General > Idle agents, and override it per agent in the editor: use the default, never stop it,
or deactivate or reset it after a number of minutes. It is off by default.

An agent counts as idle only while it has no turn under way, no running subagent, no queued
prompt, no pending permission request or question card, no unanswered message, and no background process its latest
turn started (such as a test run), and while nobody types, clicks or scrolls in its pane. A turn that ended
with a question to you in its reply counts as idle; a permission request or a question card does not. Near the end of the period
the row shows how long the agent has been idle and when it stops.

Deactivating stops the session as the context menu's Deactivate does. Resetting starts a new
conversation **without** sending the startup prompt again, so a scripted agent does not rerun its
script every time it goes idle, and a reset agent is not reset again until it has been used.
Neither applies to shell agents.

## The sidebar agent list

Each agent has a row: its avatar and name, a state dot, and detail lines under the name - agent
type, persona, status, and folder - each with a leading icon identifying what the line is. The
status line shows the agent's own status text when it has one, otherwise its terminal title. A row
that is not running is dimmed, whether it is passive and never started or was deactivated.

Turn Off Autopilot / Turn On Autopilot sit beside Lock Agent while Autopilot is on in Settings; see
[Autopilot]({{ '/latest/autopilot/' | relative_url }}).

Lock Agent shuts an agent out of agent messaging: no agent can message it, so a message cannot
start it, and it cannot message other agents. Broadcast to All Agents skips it too. The row shows a
**Locked** line while it lasts, and the lock is kept across a relaunch. Unlock Agent undoes it.
Typing into the agent yourself is unaffected, and so is **Send prompt to**: a locked agent is still
listed there, marked with a lock and "(locked)", so you know before you send. Both items are also
in the menu bar's Agents menu.

Click a row to select its agent, drag a row up or down to reorder agents - with companions moving
with their owner and the Dashboard and Pull Requests rows pinned at the top - or right-click a row
for its context menu.

The context menu offers companion creation (New Companion…, New Shell Companion), editing (Edit
Agent…, Fork Agent, Duplicate Agent), placement (Move to Workspace, Save to Bench, Bench Agent…),
opening (Open In…, Markdown Files, Config Files), and session actions (Deactivate, Register Agent,
Lock Agent or Unlock Agent, Hold Agent or Release Agent, Restart Agent, Remove Agent), showing the items that apply. A companion
shows only Edit Agent…, Open In…, and Remove Agent; a shell agent hides Register Agent. Fork carries
the source's conversation into a new agent, Duplicate copies the agent without it, and Register Agent
re-sends the registration prompt by hand. A duplicate is set up like its source: folder, type, avatar,
persona, activation mode, description, capabilities, cost tier, model and other session settings,
startup prompt, schedule and idle policy. Its schedule waits for the next occurrence, so a run the
source has just had doesn't start the copy too. It isn't locked, and it follows the Autopilot setting
in Settings, whatever the source's.

**Config Files** lists where the agent's type keeps its configuration: the user-level files first
(for Claude, `~/.claude.json` and `~/.claude/settings.json`; for Codex, `config.toml` under
`$CODEX_HOME` or `~/.codex`; for OpenCode, `~/.config/opencode/opencode.jsonc` or `.json`; for
Gemini, `~/.gemini/settings.json`; for Copilot, `~/.copilot/config.json` and `mcp-config.json`; for
Antigravity, `~/.gemini/antigravity-cli/settings.json`), then the project's own under the agent's
folder, such as `.claude/settings.json` or `.mcp.json`. Choosing one opens it in your default text
editor. A file you haven't created yet opens nothing. Shell and custom agents have no Config Files.

Move to Workspace moves the agent's session along with it. The agent leaves its current window
and its session there stops. It restarts in the destination workspace in the same conversation,
the way Restart Agent does when the conversation is kept. If the destination's window is open, the
agent appears there immediately; if not, it starts the next time that workspace is opened. A turn
in progress when the agent moves is interrupted.

Open In… opens the agent's folder in VS Code, Zed, Xcode, Finder, Ghostty or Warp; an application
that is not installed fails quietly. Ghostty falls back to Terminal.app if it isn't installed. Zed is opened through the command-line tool inside `Zed.app`, so the
folder opens in a new Zed window whether or not Zed is running, and without the `zed` shell command
installed. If that tool is missing, Knot asks macOS to open the folder in Zed instead.

Right-clicking the empty space in the sidebar opens a workspace menu: New Agent, New from Bench,
Restart All, Close All, Deactivate All, and Broadcast to All Agents…. Every item is shown, with the
ones that do not apply disabled; New from Bench deploys a saved template.

Drag the sidebar narrower than 160px and it turns compact: each agent is just its avatar, with its
state dot on the corner. Rest the pointer on an avatar to see the agent's name, its state (such as
"Awaiting input" and why) and what it says it is doing.

### Shift alternates

A line marked with a muted **⇧** has a second action. Hold Shift while the menu is open and the
line's title changes to it; choose the line (click, Return, or Shift-Return) and the action whose
title is showing runs:

| Line | With Shift held |
| --- | --- |
| Restart Agent | Restart with New Conversation |
| Deactivate | Deactivate with New Session |
| Restart All (sidebar) | Restart All with New Conversations |
| Deactivate All (sidebar) | Deactivate All with New Sessions |

Each alternate asks for confirmation, because it forgets conversations. They are offered only with
Restore conversation on launch enabled (with it disabled, Restart and the next start already begin
a new conversation), and not for a shell or a companion, which have no conversation to start over.
The ⇧ marker looks the same on macOS, Windows and Linux.

In the menu bar's Agents menu on macOS, the alternates work the same way: hold Shift with the menu
open and Restart Agent (⌘R) reads Restart with New Conversation (⇧⌘R), and Deactivate reads
Deactivate with New Session. On Windows and Linux the menu bar shows only the primary items; the
alternates are in the context menus.

## Activity status

Each running agent has one status, shown on its sidebar state dot and its dashboard card and used to
sort the dashboard.

| Status | Colour | Meaning |
|---|---|---|
| Working | Orange | Running a turn or producing terminal output. |
| Idle | Green | Quiet and waiting. |
| Awaiting input | Red | Needs you - for example a permission prompt or a question card is open. |
| Error | Red | The session ended with an error. |
| Session limit | Bright red, bold badge | The agent's provider refused the turn: its session or usage limit is reached. The dot is a stronger red than Error's, and the header and dashboard card show "Session limit" as a bold white-on-red badge. The header says when it resets, if the provider said. |

Terminal output moves an agent to Working and back to Idle after a short quiet period; typing keeps
it Working. A permission request moves it to Awaiting input immediately; Return moves it to Working
and Escape to Idle. A permission answered any other way, such as cancelled by Stop or by the session
ending, takes the agent out of Awaiting input as soon as it is answered. A shell agent stays Idle
whatever its output.

A Codex agent also warns before it reaches the limit. When Codex has used 75% or more of its 5-hour or
weekly allowance, a banner over the agent reads **Approaching usage limit**, says when that window
resets, and offers **Get more usage**, which opens Codex's usage settings. Dismiss it with the ×; it
stays dismissed until that window resets. Knot reads these figures from Codex's own session files
(`~/.codex/sessions`, or under `$CODEX_HOME`) and shows nothing if they are missing. Claude agents
don't show this yet: their ACP adapter doesn't report usage.

An agent in Awaiting input says why when it knows: hover its state dot, or read the line under its
dashboard card. A pending permission request shows its title (`permission requested for Bash`), and a
question card shows the question (`Which color?`); a
wait Autopilot started says what it read in the agent's last reply (`Autopilot: the last reply asks
you a question`). The reason goes as soon as the agent leaves Awaiting input. A session that exits non-zero, or
a panel connection that ends with an error, moves the agent to Error. A panel agent whose turn is
refused with a session or usage limit ("You've hit your session limit · resets 5:20pm") shows Session
limit instead, in red, until you send it another prompt. A Claude agent in the terminal does the
same when it prints a usage-limit notice - including "Usage limit reached · wrapping up", when Claude
lets it finish what it was doing first: it stays Session limit through the wrap-up and after it, until
you submit another prompt, and Autopilot leaves it alone. A permission the wrap-up asks for still shows
as Awaiting input, and the agent goes back to Session limit once you answer it. The dashboard's cards add a
glanceable working/thinking indicator that reflects the same status and animates on each change; the
sidebar row does not draw it.

## The conversation panel

A non-shell agent's pane is a conversation panel: the messages you and the agent exchange as they
stream, each tool call as its own card - with an icon for the tool and, for a file edit, an
added/removed line diff - and the shell commands you run from the prompt. A completed tool call
collapses to its header, while failed and running calls stay open and any call can be opened or
closed by hand. View > Collapse All Tool Calls (Option-Cmd+C; Ctrl+Shift+T on Linux and Windows) closes
them all at once: every open card goes back to its header, running and failed ones included, and
with Collapse tool calls on in Settings every run you opened goes back to its summary line. It
changes only what is open; nothing in the conversation is removed, and you can open any call again.
On Linux and Windows, Ctrl+Shift+T does nothing while a terminal pane has focus: the terminal reads it
as Ctrl+T. Use the menu item there.

When the agent hands work to a subagent, what the subagent does stays inside the card of the call
that launched it, so a subagent working beside the agent never cuts into the agent's own reply.
The card counts the subagent's tool calls under its header (`5 tool calls · 3 commands run`);
open it to see them in order, with any text the subagent wrote between them, each call a card you
can open on its own. Knot reads this from Claude Code; an agent that doesn't say which calls are a
subagent's shows them in the conversation as before.

When you resume a Claude agent whose conversation ran out of context, the summary Claude Code wrote
of the earlier part shows as one collapsed line, "Earlier conversation summarized", where it was
written. Click the line, or Tab to it and press Enter or Space, to read the summary; do it again to
hide it. An open summary can be selected like a reply, and the copy button beside its line copies
all of it.

An active turn shows a turn-in-progress indicator as the conversation's last row,
below any permission prompt. Beside it, the turn's running time and roughly how many tokens it has
sent and received, as Claude Code shows them: `42s · ~1.2k tokens`. The time is exact. The token
count is the larger of two readings: how far the agent reports its context window has grown during
the turn (this includes thinking and tool results), and an estimate at about four characters to a
token over everything the turn streamed: the agent's and its subagents' text, and each tool call's
input and output. An agent that doesn't report its context usage gets only the estimate, which
reads low for a turn that mostly thinks.

A permission request appears inline with its options as buttons, names the tool it is for, and
blocks further prompts until you answer. Under the name it shows what kind of tool it is and what it
would run, such as `execute: cargo test`. Each button says what answering with it does - Allow once,
Always allow, Deny - whatever the agent called the option; point at a button to see the agent's own
wording. Text from the agent is shown on one line and shortened if long, and characters that could
hide or reorder it, such as right-to-left overrides or zero-width spaces, are written out (`\u{202e}`).
If an agent's options don't say what they do, each is offered by its name and none is preselected;
the prompt notes that these are the agent's own words, and the Allow key leaves the request for you
to choose. Unless one of them is plainly a refusal (named "Deny", "Reject" or "No"), Knot adds its own
Deny, which refuses without picking any of the agent's options. A message sent while a response is in progress is queued
and delivered when the turn ends; a stop control interrupts the active turn.

For an agent that can take a message mid-turn - Claude, Codex and opencode advertise it - a queued
message's row also offers **Steer now**: the agent gets it inside the turn it is running, the way a
message typed into its own terminal mid-turn is picked up, rather than after the turn ends. Use it to
correct course; the agent breaks off what it was generating to read it, and a long-running command
it was waiting on may carry on in the background. Send still queues. If the turn ends just before the
message arrives, it goes back to the front of the queue and is sent as the next turn. Agents that
cannot take a message mid-turn, such as Gemini, show no Steer now.

A message sent to an agent stopped by its session limit is queued too, and goes on its own when the
limit resets - "resets 5:20pm (America/Los_Angeles)" is read as the next 5:20 pm in that zone. Its
row says it is waiting for the session limit and offers **Send now**, which sends it next without
waiting. If the provider gives no reset time Knot can read, queued messages wait until you choose
Send now. You can switch one
agent between the panel and the raw terminal without interrupting its turn or terminal process, and
each agent remembers the mode you last chose.

Replies are drawn as Markdown, so a paragraph an agent wrapped across lines reflows to the panel's
width. A line that is nothing but an inline code span stays on a line of its own, the way the agent's
terminal shows it: the rules around a Claude "Insight" block, for example, no longer run into the text
beside them.

Resting the pointer on a link in a response, or in a Markdown pane, shows the address it goes to
beside the pointer, so you can see where a link leads before you click it.
Clicking opens web links (`http` and `https`) in your browser, unless the address holds a hidden or
reordering character, which the tooltip then shows written out. Knot does not open any other kind of
link from a reply or a Markdown pane - a `file:` link, another application's link, a bare path - and
shows a notice with the address instead, so you can open it yourself if you meant to.

Point at a message to act on it. A prompt you sent shows a copy button, a save button, which opens
the prompt editor with that prompt's text so you can name it and keep it in your prompt library, and
a pin button; an agent's response shows
its controls - Copy, Reply (quotes it into the composer), Pin, Scroll to your message, and Scroll to
top. The latest response keeps its controls in view, so you can copy or reply to the answer you
just got without hunting for them; earlier ones show theirs only while you point at them, and
showing them moves nothing.

Scrolled back to read earlier messages, you stay where you are: replies streaming in and long
replies finishing their layout do not move the conversation. Only a prompt you send yourself
scrolls to the bottom to show its answer. One Knot sends for you - an inbox check or a startup
prompt - leaves your place alone unless you were already at the bottom.

The composer grows with your draft and does not scroll past its last line, so a draft cannot be
scrolled out of view. The control bar's model and effort pickers open at a fixed width, so long
model names fit whichever one is selected.

### Pinning messages

When an agent is busy, a reply you need to come back to - its question, or a message another agent
sent it - can scroll a long way up. Pin it with the pin button on the message, and it is listed in a
strip at the top of the agent's panel, most recently pinned first:

```
Response  2m   Should I drop the legacy table, or migrate it?        [unpin]
Prompt    9m   From Builder 1: PR #540 is ready for review           [unpin]
Response  14m  Two options for the cache key:                       [unpin]
+2 more
```

Click a row to jump to the message: the conversation scrolls to it, highlights it briefly, and stops
following new output so you stay there. **+N more** shows the rest. Unpin from the strip, or with the
same button on the message; a pinned prompt keeps its pin button in view.

Prompts and responses can be pinned; tool calls, `!` command cards and notices cannot. Pins last as
long as the agent's session: restarting the agent, or Knot, starts with none.

### Holding an agent

To read a reply before the agent moves on, hold it: click the hand button on any of its responses. A
strip above the composer shows the hold and what is waiting:

```
Held. Messages wait until you reply or release.  2 messages waiting     [Release]
```

While a turn runs, a response shows its button only when you point at it. To hold the agent then, or
to do it from the keyboard, choose **Hold Agent** from the agent's context menu or the Agents menu.

While an agent is held:

- Messages to it are accepted and stay unread. Knot does not prompt it to check its inbox, and if it
  is mid-turn and checks anyway, it is told to end its turn.
- A new conversation asked for by a task waits, a scheduled start is skipped, and the idle timer does
  not stop or reset the agent.
- Autopilot does not reply for you, and another agent cannot close it.

A turn already running goes on; use Stop to end it.

Your next prompt ends the hold and goes ahead of the waiting messages. If the agent is mid-turn, the
hold lasts until your prompt is delivered. A broadcast counts as your prompt to every agent it
reaches. To let it carry on without a reply, click **Release** in
the strip or the same button on a response, or choose **Release Agent** from a menu. `!` commands and answers to permission requests or
question cards do not end a hold.

The sidebar marks a held agent **Held**. A hold never expires by itself, but restarting or
deactivating the agent, or quitting Knot, ends it. Closing the window keeps it, as long as the
conversation can be resumed when you open the window again.

### Recalling a prompt

Sent a prompt with a typo, or with half of what you meant to say? While its turn is running, the
prompt shows a recall button. Click it, or choose Edit > Recall Prompt (Option-Cmd+Z; Ctrl+Shift+R on
Linux and Windows), and Knot stops the turn the way the stop control does and puts the prompt back in
the input box, with its attached files, for you to fix and send again. On Linux and Windows,
Ctrl+Shift+R works when the input box or the conversation has focus. In a terminal pane, the terminal
reads it as Ctrl+R, its history search.

- **What you were typing stays.** If the input box already holds a new draft, the recalled prompt goes
  in front of it, with a blank line between.
- **The agent still saw it.** The prompt stays in the conversation marked *Recalled*, with whatever
  part of an answer the agent had written, because there is no way to take a prompt back from an
  agent once it has it. Output of a `!` command that went with the prompt is not put back; the agent
  already has it.
- **A queued prompt comes back untouched.** If your latest prompt is still waiting in the queue,
  Recall takes it out of the queue and nothing is stopped.

Recall works on your latest prompt while its turn runs. It is not offered once the turn has
finished, for an earlier prompt, after you steer another message into the turn, or for prompts Knot
sends itself, such as an inbox check.

### Answering an agent's question

When Claude asks you something with set answers (its AskUserQuestion tool), the question appears as a
card at the end of the conversation instead of in its reply. Each question shows its options with
their descriptions: pick one, or check any number when the question allows several. Under each
question an **Other** field takes your own answer instead, or a note beside the option you picked.
**Submit** sends your answers; **Skip** tells Claude you skipped them and lets it carry on. Stop
cancels the question along with the turn.

An MCP server that asks for input (for example a setting or a confirmation) gets the same card, with
a text, number or on/off field for each thing it asks. Submit stays unavailable until every required
field is filled and every number is in range.

The card takes the keyboard when it appears, and your draft in the composer is kept:

| Key | On the card |
| --- | --- |
| ↑ ↓ | Move between options, and on into the next question. |
| Tab, ⇧Tab | Next or previous field. |
| Space | Pick the option, or check and uncheck it. |
| Return | Pick the option and go to the next question. |
| ⌘Return | Submit. |
| Escape | Skip. In a text field, the first Escape leaves the field and keeps what you typed. |

While a question card is open the agent shows Awaiting input with the question as its reason, a
prompt you send waits in the queue, and scheduled runs and idle shutdown leave the agent alone, as
for a permission request. If Claude withdraws the question, the card goes away by itself.

### Finding text in a conversation

Press ⌘F in an agent's panel, even while typing in the composer, to open a find bar above the
conversation. What you type is found in your prompts and the agent's replies, ignoring case, and
every match is highlighted; the bar shows which match you are on, like `2 of 5`. Return and
Shift-Return, or the arrow buttons, step to the next and previous match and scroll the
conversation to it. The `.*` button switches to regular expressions (for example `v\d+\.\d+`);
add `(?-i)` to a pattern to match case. Replies are searched as they read, so a link's address and
Markdown formatting don't match. A resumed conversation's summary of its earlier part is searched
too, even collapsed: stepping to a match inside it opens it. Tool calls, shell output and notices
are not searched.
Escape closes the bar and puts you back in the composer.

### Inserting a saved prompt

To start a message from a [library prompt]({{ '/latest/personas-prompts/' | relative_url }}),
type `/` in the composer, or click the Insert Prompt button (the book icon in the control bar)
or press ⌥⌘I while the composer has focus. The button opens a searchable list of your prompts;
typing filters them by name or text, Up and Down move, Return inserts and Escape closes the list
without changing anything. The prompt replaces any selected text, or goes in at the caret.
Nothing is sent until you send it yourself. With an empty library, the list offers to open the
Prompts window. ⌥⌘I can be changed on the settings window's Keyboard tab.

Variables in the prompt are expanded for the agent whose composer it is:

| Variable | Expands to |
|---|---|
| `agent.name` | The agent's name. |
| `agent.id` | The agent's Knot agent ID. |
| `agent.type` | The agent's type. |
| `folder` | The folder's absolute path. |
| `folder.name` | That path's last component. |
| `workspace` | The workspace's name (empty if none). |
| `branch` | The folder's current branch (empty outside a repository). |
| `date` | Today's date as `YYYY-MM-DD`. |
| `clipboard` | The text on the clipboard when you choose the prompt (empty if it holds no text). |

For example, copy an error message, then insert a prompt reading
`{% raw %}Explain this error: {{clipboard}}{% endraw %}`. The copied text lands in the composer,
and copying something else while it expands does not change it. `{% raw %}{{clipboard}}{% endraw %}`
is always empty in a startup prompt, which is sent without you choosing it, and the agent editor
warns when a custom startup prompt uses it.

## Find File

**Edit > Find File…** (⌘⇧F) searches the selected agent's folder for a file and hands its path to
the agent: in the conversation panel it's inserted where the cursor is in the message box, and for a
shell agent it's typed at the prompt without pressing Return. Type part of a path - `lib`, or a few
letters spread across it like `kgs` for `crates/knot-git/src` - and pick a result with the arrow
keys and Return, or click it. Esc or a click outside closes the finder.

Results are ranked the way the original Knot ranked them: a match in the file's name beats one in a
directory above it, and letters that run together beat scattered ones. The `@` lookup in the message
box uses the same ranking, so both list the same files in the same order. The folder is listed as it
is for `@`: a git repository's tracked and untracked-but-not-ignored files, otherwise every file
outside version-control and dependency directories, up to 50,000.

## Subagents and processes

A coding agent can delegate work to a subagent from within its turn. Knot records each subagent as
its kind, its task, when it started, and whether it is running, finished, or failed. Subagents come
only from what the agent reports itself - never inferred from processes or output - and no
operating-system process is attached to one. A finished subagent's record stays until the agent's
turn ends, when records are discarded. An agent whose type cannot report subagents shows the list as
unavailable rather than empty.

A panel agent's pane also has an MCP servers section listing the servers the agent has, with each
one's state. The chevron at the start of a row lists the tools that server provides, by name and
description, fetched when you open it. Knot's own tools are listed directly. Another server is
asked with `tools/list`, without credentials: a server needing sign-in says so, and a disabled or
unconnected one is not contacted. A stdio server is started for the listing only with its exact
command and arguments, and is stopped as soon as the list arrives. Codex's listing gives them.
Claude Code and Gemini print only one line, so Knot looks the server up by name in the agent's own
configuration (`~/.claude.json` and `.mcp.json`, or `.gemini/settings.json`) and uses an entry only
when it reproduces that line exactly and every matching entry agrees. A matching entry that uses
`${VAR}` placeholders, or a same-named entry Knot can't read, stops the server being started.
Servers that come only from managed or enterprise MCP configuration, or from Claude Code plugins or
Gemini extensions, aren't found this way.

Your agent's account may offer servers you never set up. Claude, for example, lists every
claude.ai connector, and each one you haven't connected reads as "Needs authentication". To stop
one counting as needing attention, click the crossed-out eye at the end of its row. It moves to
the bottom of the list under "Not connected — dismissed", and the collapsed section stops naming
it. Click the eye on a dismissed row to bring it back. Knot remembers dismissed servers by name,
for every agent and across launches. A dismissed server that connects is no longer dismissed: it
is listed with the others again, and if it later needs authentication or fails, it is named as
needing attention like any other.

If you added Knot's own server to the agent's CLI yourself (for example with `claude mcp add`),
that copy is shown on Knot's `knot` row rather than as a second row. A copy can't sign in to
Knot's local server: it has no credential for it, so the CLI reports it as needing authentication,
and every other `claude` session on your Mac keeps retrying it. Knot's row then says so, and the
collapsed section names it as needing attention. For a Claude agent the row also has a red trash
button: after you confirm, Knot runs `claude mcp remove --scope <scope> -- <name>` for each
configuration file the entry was found in (user, local or project), then checks the servers again.
Your agents are unaffected, since Knot gives each session its own authenticated `knot` server.
A copy that connects is only noted on the row.

A row that needs authentication, has failed, or is waiting for approval or disabled has an
external-link button. It opens an "MCP" terminal beside the agent, in its folder, running the
agent's own MCP command, and you finish there. Knot doesn't sign
in for you. When the terminal exits, the section checks the servers again. Clicking the button
again for the same server shows the terminal that's already open rather than opening another. The
terminal belongs to the window that opened it: it isn't restored when Knot restarts, and if the
window closes while it's still open, it's removed the next time that workspace opens.

The selected agent's pane has a collapsible processes section, present in both views and collapsed
by default. An artifact panel open beside the pane leaves it in place; it is hidden only while that
panel is expanded over the content area. Expanded, it lists subagents first, then the processes running underneath the agent's
session - the shell for a shell agent, the adapter for a panel agent - however deep. Each process
row shows its command line, elapsed runtime, process identifier, and background or foreground
classification; each subagent row shows its kind, task, elapsed time, and state, and no process
identifier. The header names what is running when collapsed, gives the counts when expanded, and
says so when nothing is.

Every process row offers a terminate action, which asks for confirmation naming the command line
before ending that process alone - never its siblings, its parent, or the agent's session root. A
row can also copy the process identifier, copy the full command line, or open the platform's process
viewer (Activity Monitor on macOS). A subagent row offers only copying its task.

## Source contracts

- openspec/specs/agent-editor-ui/spec.md
- openspec/specs/agent-launch-command/spec.md
- openspec/specs/agent-lifecycle/spec.md
- openspec/specs/agent-list-ui/spec.md
- openspec/specs/activity-detection/spec.md
- openspec/specs/working-indicator/spec.md
- openspec/specs/acp-panel-ui/spec.md
- openspec/specs/agent-subagents/spec.md
- openspec/specs/agent-processes/spec.md
