---
title: Coordination
version: latest
permalink: /latest/coordination/
---

# Coordination

Knot hosts a local MCP server that its agents connect to as tool clients. Through that server an agent registers itself, messages its teammates, inspects the roster, plans and dispatches work, and shows artifacts to the user. This page describes the observable behaviour: the server's endpoints, the tool surface, and the rules that govern messaging, the registry, the task graph, and agent hooks.

The [Agents]({{ '/latest/agents/' | relative_url }}) page covers what an agent is; coordination is how agents act on each other and on the workspace. [Git and worktrees]({{ '/latest/git-worktrees/' | relative_url }}) covers the repository tools named below.

## The local MCP server

Knot runs the server bound to loopback only (`127.0.0.1`) on a configurable port that defaults to `8766`. It is enabled by default and can be turned off in [Settings]({{ '/latest/settings/' | relative_url }}); when it is off, no port is opened and agents receive no registration prompt. Change the port when another service already holds the default.

Once started, the server runs until Knot quits. Closing a window, including the workspace manager and the last one open, does not stop it, because agents in other windows are still its clients. On quit it stops and releases the port.

| Request | Purpose |
| --- | --- |
| `POST /mcp` | MCP JSON-RPC 2.0: `initialize`, `tools/list`, and `tools/call`. |
| `GET /mcp` | Server-sent events stream. |
| `GET /health` | Liveness check; returns success without initialization. |
| `GET /` | Basic server information. |
| `GET /api/v1/agent/status` | Plain-JSON status array, one entry per agent. |

The status endpoint exists for external tooling. Each entry carries the agent id, name, folder, state, agent-set status text, registered flag, agent type, session id when present, and hook metadata when non-empty, with keys in a stable order.

### Authentication

Every request except `GET /health` must carry a credential Knot issued, as `Authorization: Bearer <credential>`. A request without one, or with one Knot did not issue, gets `401`; a credential used on a route it does not cover gets `403`. Either way nothing changes. The server also answers only requests whose `Host` is `127.0.0.1:<port>` or `localhost:<port>`.

| Credential | Who holds it | Accepted on |
| --- | --- | --- |
| Agent tool credential (`knot_a_…`) | One agent Knot launched, for that launch only | `/mcp` and `GET /api/v1/agent/status` |
| Agent hook credential (`knot_h_…`) | The same agent's hook scripts, in its environment | The two hook routes, for that agent only |
| Client token (`knot_c_…`) | MCP clients you register yourself | Every route |

Knot gives each agent it launches a fresh pair when the agent starts, restarts or resumes, and revokes it when the agent stops: a request from an agent's previous process is refused. The tool credential travels in the MCP request headers Knot hands the agent's adapter, never in a URL. Agents Knot launches need no setup.

The client token is for clients you register yourself - an agent CLI running outside Knot, say. Copy it, and the ready-made command for your CLI, from **Settings > MCP**; the command reads the token from the `KNOT_MCP_CLIENT_TOKEN` environment variable, so set that first. Most CLIs keep the token in their own configuration file in plain text; if it leaks, regenerate it on the same tab, and run the command again for every client you registered. The token is kept in your macOS Keychain and stays the same across restarts.

**Upgrading:** a client you registered before Knot required a token is refused until you run its installation command again.

Each agent's URL names it (`…/mcp?agent=<id>`). Who a connection is comes from its credential, and the name in the URL must agree with it. A connection presenting an agent's tool credential is bound to that agent: a tool call naming a different caller fails and changes nothing, and only a new connection with that agent's credential replaces it. A connection with the client token is bound to no agent, may not act for any agent Knot launched, and registers an agent only by calling `register-agent` for one no live connection holds. A request on a bound connection marks its agent registered without any tool call, which is how a resumed agent reappears registered before it does anything.

If an agent's adapter stops sending its credential, its calls to Knot's tools are refused and its pane shows **Knot tools unavailable**; the MCP tab counts the refused attempts. When a Claude agent's options or environment make its adapter put the MCP configuration on the Claude CLI's command line (`--settings`, `--sdk-url` or `CLAUDE_CODE_EXECUTABLE`), the agent's conversation says so at launch.

## Tool catalog

`tools/list` returns the tools below. Every call returns a single text result; a failure sets the error flag with an explanation instead of failing the request. A call that omits a required argument names the missing argument.

### Registration and discovery

| Tool | Purpose |
| --- | --- |
| `register-agent` | Mark the calling agent registered, optionally with a session id; returns the unread count and the visible members. |
| `list-agents` | List the agents the caller may see, each with folder, status, registered flag, and registry fields. |
| `describe-agents` | Find registry candidates carrying every requested capability tag, ranked cheapest-idle-first; omit tags to list all visible entries. |
| `list-repos` | List repositories discovered under the configured source folder, with their worktrees. Takes no arguments. |
| `list-worktrees` | List one repository's worktrees as name and absolute path. |

### Messaging

| Tool | Purpose |
| --- | --- |
| `send-message` | Send one message to one agent in the caller's workspace. |
| `check-messages` | Read the caller's unread messages, marking them read unless a non-destructive read is requested. `includeRead: true` lists read messages too, and `since` (an RFC 3339 time) limits the list to messages sent at or after it. A `notice` in the result means a `resetContext` task is waiting for the caller to end its turn, or the user is holding the caller. |
| `broadcast-message` | Send one message to every eligible agent in the caller's workspace; returns the count created. |

### Agents and worktrees

| Tool | Purpose |
| --- | --- |
| `create-agent` | Create an agent from explicit fields, or deploy a bench template; the new agent is attributed to the caller. |
| `close-agent` | Close an agent, allowed only for an agent the caller created, and not while the user is holding it. |
| `create-worktree` | Create a worktree on a new branch and return its path; `path` puts it where the project says worktrees go. |

By default agents create agents and worktrees without asking. To approve the risky ones yourself, turn on **Settings → MCP → Ask before agents create risky things**. Two kinds of call then wait for a dialog that names the agent asking, the command and the folder: `create-agent` for a shell agent that runs a command, and a worktree (from `create-worktree`, or `create-agent` with `createWorktree: true`) placed outside the repository's parent folder. A plain shell, and a worktree beside its repository, still go ahead without asking. **Deny** or closing the dialog fails the call and creates nothing. Control, bidirectional and zero-width characters in the command or folder are shown written out (for example `\u{202e}`), never obeyed; the repository trust banner shows git settings the same way.

Knot sets no time limit on the wait, and posts a desktop notification if the window isn't active (with desktop notifications on). The agent's own client can still give up. When it does, the call creates nothing and the dialog says the request expired.

| Agent | Waits | To change it |
| --- | --- | --- |
| Claude Code | 1 hour | `MCP_TOOL_TIMEOUT` (milliseconds) |
| opencode | 10 minutes | Fixed |
| Gemini CLI | 10 minutes | Fixed |
| Codex | 5 minutes | Fixed |

Claude Code on its own gives up after 60 seconds, so Knot raises the limit for its own server, and no other, on sessions started while the setting is on. Restart an agent that was already running when you turned it on. If you set `MCP_TOOL_TIMEOUT` in the environment Knot starts in, or under `env` in a Claude settings file, Knot leaves your value in charge; 60000 or less keeps the 60-second limit. The other values are each client's default for the servers Knot hands it.

### Status and display

| Tool | Purpose |
| --- | --- |
| `set-status` | Set the agent's human-readable status text; an empty string clears it, separate from the automatic state. |
| `set-working-directory` | Tell Knot which git working tree the agent is working in (a worktree's root), so the git panel, the header's diff stat and the dashboard cards show that tree instead of the agent's folder. An empty path, or the agent's own folder, goes back to the folder; a restart or deactivation clears it. The agent's session keeps running where it started. |
| `display-markdown` | Show a Markdown file in the calling agent's panel, optionally expanded. |
| `view-mermaid` | Show a Mermaid diagram in the calling agent's panel, optionally titled. A source over 64 KiB is refused; a diagram with more than 500 nodes or 2,000 edges is shown as too large to draw. |
| `show-checklist` | Show a checklist of questions and checkbox items in the calling agent's panel. The user answers in place and presses Send to deliver the answers. Calling it again keeps answers for unchanged items. |
| `get-checklist` | Read the checklist as the user has left it: ticks, answers, and whether it was sent. |

#### Getting back to an earlier file

When an agent shows a new Markdown file over the one you were reading, the
earlier one is not lost. The files button in the Markdown section's header lists
the files the agent has shown before, most recent first; choose one to read it
again. The agent's context menu has the same list under **Markdown Files**.

#### Approving and reviewing a Markdown file

A Markdown file shown with `display-markdown` offers **Approve** and **Review** in
its header. Approve sends the agent `Approved: <file>`, naming the file (relative to
the agent's folder when it is inside it), so the agent knows exactly what was
approved even if something else is waiting. Review starts a reply in the composer
that names the file; type your comments under it and press **Submit Review**, or,
for an agent in the panel, press **Approve** instead to approve with those comments:
the agent receives `Approved: <file>, with these review comments:` followed by
them.

#### Checklists

Use a checklist when an agent needs several answers or confirmations from the
user at once. The list stays in the artifact panel instead of scrolling away in
the conversation. Each item has an `id`, the `text` to show, and a `kind`:
`check` for a checkbox (the default) or `question` for a free-text answer.

```json
{
  "agentId": "<your agent id>",
  "title": "Before I release",
  "items": [
    { "id": "tests", "text": "The test suite passes on your machine" },
    { "id": "version", "text": "Which version number should this be?", "kind": "question" }
  ]
}
```

The user's ticks and answers are recorded as they make them, and
`get-checklist` returns them at any time. When the user presses Send, the agent
receives the whole list as one message, each item with its id and its tick or
answer. Calling `show-checklist` again updates the list and keeps the answers
for items whose id and kind are unchanged. Closing the checklist and reopening
the panel restores it with its answers.

### Planning tasks

| Tool | Purpose |
| --- | --- |
| `plan-tasks` | Commit a task graph for the caller; returns each task's resulting state. |
| `dispatch-task` | Deliver a ready task's goal to its assignee and mark it dispatched. |
| `complete-task` | Report a task done or failed and apply the downstream rules. |
| `task-status` | List every task in the caller's committed graph with state, assignee, and dependencies. |

## Sending messages

`send-message` is a direct message to one agent; `broadcast-message` creates one message per eligible recipient in the caller's workspace, excluding the sender, unregistered agents, and shell agents. The sender must be registered or the send is rejected. Messages are held in memory only and do not survive a restart.

Routing is workspace-scoped: a recipient outside the sender's workspace is treated as not found. Shell agents cannot receive messages. A companion agent can only send to and receive from its owner, and broadcast applies the same filter per recipient.

A locked agent is shut out of agent messaging. A direct send to it fails with "Recipient is locked and cannot receive messages", so the message never starts it; broadcast skips it; and `dispatch-task` passes over it when matching by capability, or fails when it is the named assignee. A locked agent's own sends fail with "Locked agents cannot send messages", and its broadcasts reach no one. `list-agents` and `describe-agents` report `locked` for each agent.

A held agent is one whose conversation the user is reading ([Holding an agent]({{ '/latest/agents/' | relative_url }}#holding-an-agent)). Unlike a locked one it still receives messages: a send succeeds, the message stays unread, and the agent is prompted to read it once the user replies or releases it. Until then its `check-messages` lists no unread message and returns a `notice` telling it to end its turn, and `close-agent` on it fails with a message saying to try again later. `list-agents` and `describe-agents` report `held`, so check it before treating an idle agent with unread work as stuck.

A new message is unread. `check-messages` returns the caller's unread messages and, by default, marks them read; the caller can request a non-destructive read that leaves the flags alone. Unread queries report whether anything is unread and the most recent unread message id. Cleanup caps stored read messages at 100, dropping the oldest read messages and never an unread one.

`check-messages` with `includeRead: true` also lists messages already read, each marked `read: true`, and `since` (an RFC 3339 time, in the form each message's `timestamp` is given) limits the list to messages sent at or after it. A check marks read only the messages it returned, so one that `since` left out stays unread.

A message an agent has read is owed a reply until the agent writes to its sender; anything it wrote after the message was sent counts, even if it had not read the message yet. A broadcast is never owed one, nor is a dispatched task's goal - the task is reported with `complete-task` - nor a message from an agent that has since been removed. When an agent is restarted with a new conversation, the messages it has not replied to since reading them are marked unread again - including one it read just after reporting to the same sender, since that report may have been about something else; such a message comes back only once - and the new conversation's first turn says so: it gives the agent's last status, and the sender and send time of each of those messages, so the agent can read them in full and pick the work up. Each sender of those messages is told too, with one message from the reset agent saying its conversation was reset and naming when each message was sent; the messages are back in its inbox, so there is no need to resend them. Such a notice is never owed a reply and doesn't count as one. A restart that keeps the conversation changes none of this.

When a message is stored and the recipient is idle, Knot delivers a short "check your inbox" prompt. If the recipient is working, mid-turn, or has a permission request outstanding, the message waits and is surfaced at its next transition to idle. A recipient is nudged at most once per message. A direct send to a deactivated agent starts its session; a broadcast never starts one. A nudge queues behind the agent's active work rather than interrupting it, and its text tells the agent to continue its previous work if the inbox is empty.

## The agent registry

Every agent and bench template carries a one-line description, a set of capability tags, and a cost tier of `low`, `medium`, or `high`, defaulting to `medium`. Tags are opaque: matched by case-insensitive equality, never parsed, and never restricted to a fixed list. Each entry also reports derived fields the caller does not set: the tools reachable by its agent type, and its status, which for a live agent is the automatic state, the agent-set status text, and the registered flag, and for a template is `template`.

`describe-agents` answers a capability query with the entries carrying every requested tag, ranked so the cheapest agent able to start soonest comes first: idle live agents, then live agents that are working or held by the user, then deployable templates; within each group by ascending cost tier, then name. The ordering is a recommendation, not an assignment. A tag no entry carries returns an empty list rather than an error.

An orchestrating agent learns its team by querying the registry rather than from stored text that names teammates, so adding, retagging, removing, or re-pricing an agent changes the next query's answer with no edit elsewhere.

## Planning work with the task graph

Work split across more than one agent, or into more than one task for a single agent, is dispatched from a committed graph. A single hand-off stays an ordinary message and needs no plan. Each task carries an id unique within its graph, a goal, an optional assignee (a visible agent, or a set of capability tags resolved at dispatch time), dependencies on other tasks in the same graph, and a state. A graph is owned by one agent, is runtime state, and is discarded when its owner is removed.

A commit is rejected, leaving any previous graph intact, when a dependency names a task absent from the graph, a task depends on itself, the dependencies form a cycle, or the graph exceeds the task limit. Validation happens at commit, not at dispatch.

| State | Meaning |
| --- | --- |
| `pending` | Waiting for one or more dependencies to finish. |
| `ready` | Every dependency is done; it may be dispatched. |
| `dispatched` | Delivered to its assignee; only its owner reports it done or failed. |
| `done` | Reported complete. |
| `failed` | Reported unsuccessful; tasks that depend on it become blocked. |
| `blocked` | A dependency failed; it stays blocked until a new plan changes its dependencies. |

On commit, a task with no dependencies is `ready` and every other task is `pending`. A `pending` task becomes `ready` as soon as all its dependencies are `done`. `dispatch-task` delivers a ready task's goal to its assignee under the messaging rules and marks it dispatched; it is refused, leaving the task ready, when the caller has no committed graph, the task is not ready, no candidate resolves for a tag assignee, or messaging rejects the delivery, and a refusal names the dependencies that are not yet done. `complete-task` reports a task done or failed and returns which tasks became ready and which became blocked. `task-status` lists the graph, and is an empty list rather than an error before anything is planned.

A task can also carry `resetContext: true`, for a step that should start clean rather than in the conversation the assignee's last step left behind. Dispatching it delivers the goal as usual, then restarts the assignee on a new conversation as soon as it is not working or awaiting input - a step still under way is finished first, never cut short. The goal waits in the assignee's inbox through the restart, and the assignee is prompted to read it only afterwards. If the assignee checks its inbox before the restart, `check-messages` leaves the task out and returns a `notice` instead, asking it to finish and end its turn. An agent cannot dispatch such a task to itself, since the restart would end its own turn, nor to an agent still holding another dispatched task that has not been reported done or failed - an agent idle while it waits on a reply has already read that task, and a new conversation would lose it. Such a restart also waits while the assignee owes a reply on a message it has read - a brief sent with `send-message` is work in hand, just as a dispatched task is. A restart also clears the working directory an agent set for itself, so a plan whose steps work in a worktree should name that worktree in each such task's goal.

Committing a graph while one exists preserves the state of tasks present in both and never cancels, recalls, or duplicates a dispatched task. Committing also shows the plan in the owning agent's panel as a diagram of tasks and dependencies, with each task's current state.

## Agent hooks

Knot ingests plugin hook events from Claude and Codex agents over `POST /api/v1/agent/register` and `POST /api/v1/agent/status`. A hook request needs the agent's hook credential, and may then report only for that agent, or the client token, and then only for an agent Knot did not launch. The hook scripts Knot ships read the server's address, the agent's id and its credential from `KNOT_MCP_URL`, `KNOT_AGENT_ID` and `KNOT_MCP_TOKEN`. Every body is JSON carrying at least `agent_id`; a missing or unparseable id returns 400. The body may also name the agent type (`agent`, defaulting to `claude`), a `session_id`, a `source`, a `hook`, a `status`, and a nested `payload`. The routes dispatch on the agent type: `claude` uses the Claude handler, `codex` uses the Codex handler on the status route, and any other type is rejected.

For Claude, a `source` of `startup` is full registration and `source` of `resume` is a session-id update; successful registration marks the agent registered and returns the member list. On the status route, `running` maps to Working, `idle` to Idle, and `input` to Awaiting input, and any other value is 400; an `input` status also raises a desktop notification carrying `payload.message` when present. Codex acts on a `payload.type` of `agent-turn-complete`, setting the agent Idle and recording `payload.thread-id` as its session id; any other event is 400.

Hooks also merge known non-empty fields into the agent's metadata: for Claude `transcript_path`, `cwd`, `model`, and `session_id`; for Codex `cwd`, `thread-id`, and `turn-id`. Knot reads a Claude `transcript_path` only when it is a regular file inside Claude's transcript folder (`projects` under `CLAUDE_CONFIG_DIR`, or `~/.claude`), and then only its last 8 MiB. The status route additionally accepts subagent lifecycle events identified by their `hook` field. A dispatch records a running subagent with its task, and its kind when given; a completion marks it finished or failed with its reason. Reporting a subagent never moves the agent's own activity status. An event missing a required subagent identifier is rejected, while a completion for an identifier Knot never dispatched is accepted and ignored.

For a Terminal-mode agent, a Claude `Stop` hook or a Codex turn-complete event also triggers Autopilot classification of the agent's last message, when Autopilot is enabled and an API key is configured. Agents in the agent panel post no hooks; their workspace window triggers Autopilot when a turn ends. See [Autopilot]({{ '/latest/autopilot/' | relative_url }}) for what Autopilot does with that classification.

## Source contracts

- openspec/specs/mcp-server/spec.md
- openspec/specs/mcp-tools/spec.md
- openspec/specs/mcp-messaging/spec.md
- openspec/specs/agent-registry/spec.md
- openspec/specs/task-graph/spec.md
- openspec/specs/agent-hooks/spec.md
- openspec/specs/autopilot/spec.md
