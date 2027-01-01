
## 1.51.0 - 2027-01-01

### Added
- Make MCP creation confirmation opt-in


### Fixed
- Let Claude wait for an MCP creation confirmation



## 1.50.0 - 2026-12-30

### Added
- Let the user hold an agent
- Keep a held agent from its inbox and from close-agent
- Rank a held agent with the busy ones
- Hold an agent while reading its reply


### Changed
- Name the times behind a fresh-context restart


### Documentation
- Record the gpui forks on gpui-kit 1.2
- Describe holding an agent


### Fixed
- Refuse chained symlinks that leave the app bundle
- Count PAX sizes toward the unpack cap
- Kill npm's install scripts when an npm call ends early
- Declare knot-processes for Unix only
- Count a reply sent before the message was read
- Reopen a brief that crossed with a report
- Hand an early-answered brief over only once
- Run taskkill from System32 and log its failures
- Withdraw a fresh-context reset once its task is read
- Hold a resetContext task until its restart
- Find text in replies with footnotes
- Send from the composer before the input sees Enter
- Cancel destructive confirmations on Enter
- Update zbus and zvariant for RUSTSEC-2026-0740 and 0741
- Confirm the milder dialogs on Enter again
- Show MCP confirmations one at a time
- Start an MCP confirmation's delay in the active window
- Close the gaps review found in holding an agent
- Withdraw an Autopilot reply a steer hands back to a held agent
- Close an inputs sheet whose agent went before it opened
- Keep typing from denying an agent's request
- Hold and release an agent from its menus



## 1.49.1 - 2026-12-28

### Fixed
- Open links reliably and keep the URL label off them
- Keep links clickable through stray scrolls
- Fit the URL label's gap to each link's own text
- Update zbus for RUSTSEC-2026-0724



## 1.49.0 - 2026-12-23

### Added
- Add Warp to the Open In menu
- Collapse a resumed session's context summary
- Find and copy text in context summaries


### Changed
- Share one copy control across prompt, reply and summary


### Documentation
- Name Ghostty in the Open In docs


### Fixed
- Make the repository trust banner noticeable
- Mark agents working below a refused folder
- Tell a stalled schedule timer from a sleep
- Keep a stale bench entry and report it in a toast
- Don't deploy a bench entry removed while its toast is open
- Open the application menus from the title bar on Windows and Linux
- Restart agents in error past the unanswered-brief hold
- Disable unhandled in-window menu items and open the menu with F10
- Keep F10 with a focused terminal pane in the spec and docs



## 1.48.0 - 2026-12-16

### Added
- Make-feed bin builds the release feed manifest


### Changed
- One platform key list, testable advisory carry


### Fixed
- Read bench templates live from settings
- Time out ACP adapter npm calls and share one runner
- Abandon a refresh claim older than a ceiling
- Build the adapter search path with the platform separator
- Split PATH with the platform separator and honour PATHEXT
- Launch npm-installed adapters on Windows and kill npm's tree
- Keep a failed self-update visible when its report is lost
- Gate the update report display to macOS
- Restart an idle agent held only by an unanswered brief
- Count the reply grace from the user's last pane activity
- Search only absolute exec-path entries, no Windows fallbacks



## 1.47.0 - 2026-12-12

### Added
- Scaffold the updater crate
- Parse the release manifest
- Verify the manifest signature
- Decide whether a manifest offers an update
- Fetch and check the release feed
- Download and verify an artifact
- Persist the in-app updater settings
- Check for Knot updates and announce them once
- Add Knot > Check for Updates…
- Add the Updates section to Settings > General
- Detect a Homebrew-installed Knot
- Add the update window
- Stage updates beside the running bundle
- Unpack the app archive safely
- Check the staged bundle before install
- Add the replace helper and its report
- Install and restart from the update window
- Accept only SLH-DSA (minisign 2) signatures


### Changed
- Drop adapter_path free functions


### Documentation
- Note the terminal takes Ctrl+Shift+T/R off macOS
- Explain how Knot updates itself


### Fixed
- Stop Ctrl+Alt chords firing on AltGr characters
- Show a stopped agent as Not running, not Idle
- Drop a stopped agent's stale wait reason from its card
- Stop refresh caches from re-running work that is still in flight
- Install npm adapters into a Knot-owned prefix
- Keep #558's tests compiling on Windows
- Read the install report on macOS only
- Re-export update_window::open on macOS only
- Flag only advisories the offer fixes
- Give feed requests their own short timeout
- Use the feed and download transports
- Clear group and world write bits when unpacking
- Swap the bundle atomically with renamex_np
- Make the replace helper trust only the signed record



## 1.46.1 - 2026-12-10

### Fixed
- Stop reply Markdown slicing inside multi-byte chars



## 1.46.0 - 2026-12-09

### Added
- Recall the latest prompt back into the composer


### Changed
- Move Report an Issue onto Postillion v0.2.0
- Update Report an Issue to Postillion v0.3.0
- Name the plan cache entry type
- Run worktree creation and roster saves off the store lock


### Documentation
- Specify how a folder's repository is resolved for the trust check


### Fixed
- Show the CLI copy of Knot's server on Knot's MCP row
- Address review of the MCP CLI-copy removal
- Address second review of the MCP CLI-copy removal
- Keep a reply's code-span-only lines on their own line
- Mark a pull request that conflicts with its base
- Bound adapter line length, logged lines and pending requests
- Bound Mermaid diagrams the plan pane draws
- Build the app-log line cap only where it is read
- Skip adapter lines that are not UTF-8 instead of ending the session
- Redact before cutting a logged adapter line
- Escape and label permission prompts by option kind
- Refuse permission requests without guessing at the agent's options
- Never take an option that reads as allowing for a refusal
- Never restart a session the user is working in on a schedule
- Skip, not defer, a scheduled run that finds a turn in progress
- Build hook JSON with escaping, and time out waiting for Knot
- Key the git dirs cache on the folder's real path, Unix only
- Save roster snapshots in the order they were taken


### Performance
- Count the turn's tool sizes incrementally
- Resolve a folder's git dirs once while nothing they came from changes



## 1.45.0 - 2026-12-01

### Added
- Pin messages in an agent's conversation


### Changed
- Share one display escaper with the trust banner
- Build the credential redaction pattern from the prefixes


### Fixed
- Open only web links from rendered Markdown
- Re-resolve git dirs on every trust check
- Log hooks only when debugging, privately
- Expire confirmations whose call stopped waiting
- Remove the legacy hook log folder at startup
- Carry the schedule when duplicating an agent
- Count a turn's tool calls and context growth in its tokens



## 1.44.0 - 2026-11-26

### Added
- Shift alternates in the agent row and sidebar menus
- Native Shift alternates in the Agents menu bar
- Collapse every tool call in the conversation at once
- Authenticate every MCP request
- Deliver MCP credentials to launched agents
- Say when an agent's MCP credential is on a command line
- Give the MCP credential only to adapters checked to send it
- Confirm MCP-created commands and distant worktrees
- Count refusals over the last hour and since the last success
- Manage the MCP client token and show refused connections
- Give Copilot the MCP credential
- Check a repository's configured programs before running git
- Ask before running git in a repository whose settings run programs


### Changed
- Remove the unguarded ACP session id setter


### Documentation
- Describe Shift alternates in the agent and sidebar menus
- Describe MCP authentication, the client token and confirmations
- Say which hooks run for worktrees agents create


### Fixed
- Keep a late session id from undoing a new session
- Rename to Collapse All Tool Calls and reopen a failed call
- Open the MCP handover terminal as a user's companion
- Save the layout the MCP handover terminal opens
- Confine hook transcript reads
- Keep the client token off launched agents
- Never overwrite a client token the Keychain could not read
- Refuse a FIFO transcript without blocking
- Keep MCP credentials out of the application log
- Give no MCP server to an adapter that gets no credential
- Keep the MCP client token across launches off macOS
- Put a hard cap on agents in the refusal table
- Show hidden characters in the MCP confirmation dialog
- Only a click allows an MCP confirmation
- Validate before asking, one confirmation per agent
- Keep the client token out of installation commands
- Start the token's staging file fresh on every save
- Show invisible letters and backslashes in MCP confirmations
- Return a failed session delete, and rewrite logs.json whole
- Colour a permission mode only when it is a known one
- Keep a session delete inside the agent's history directory
- Quote the folder in a shell agent's start command
- Pin the settings git runs Knot's calls with
- Read a hook's transcript only from the agent's transcript directory
- Pass a shell agent's folder in its environment
- Pass who started a git call instead of reading it off argv
- Let a repository answered "Not now" be reviewed again
- Drop the unused declined-list accessor
- Check submodules and stop asking about settings Knot turns off
- Check index gitlinks and treat too-deep submodules as untrusted



## 1.43.0 - 2026-11-25

### Added
- Make the workspace layout mode a closed enum
- Add the workspace layout rules
- Route removal, moves and companions through the layout rules
- Normalize each workspace's UI state on load
- Layout geometry and divider drag
- Route every agent selection through the layout rules
- Draw a layout's panes through render_agent_pane
- Name, dim and focus the panes of a multi-pane layout
- Add a Layout menu to the content header
- Hold terminal panes at their size during a divider drag
- Show a new companion beside its owner and focus it
- Keep the selection on a shown agent when one is removed
- Show the Layout menu as an icon of the current mode


### Changed
- Split settings/store.rs by concern
- Split settings/store/tests.rs by concern
- Move lib.rs tests to a sibling tests.rs
- Split tasks/tests.rs by concern
- Split client/tests.rs by concern
- Split tests/http.rs by concern
- Split server.rs by concern
- Split pull_request/tests.rs by concern
- Split app_bootstrap.rs by concern
- Split app_state.rs by concern
- Split app_support.rs by concern
- Split consts.rs by concern
- Split tests/l10n_catalog.rs by concern
- Split pull_request_state/tests.rs by concern
- Split panel_view/tests.rs by concern
- Split panel_state/tests.rs by concern
- Split panel_session.rs by concern
- Split workspace_window/panel/prompt.rs by concern
- Split workspace_window/render/mod.rs by concern
- Split workspace_window/window.rs by concern
- Split workspace_window/render/sidebar.rs by concern
- Share the split ratio bounds with the store


### Documentation
- Add a scar for cmd- keystrokes in bindings and tests
- Point the render module doc at root.rs
- Document workspace layouts
- Say how layout ratios and terminals behave in a drag


### Fixed
- Bind question card Submit to secondary-enter
- Commit and About windows follow system light/dark
- Keep a subagent's activity inside its delegation card
- Keep focus on the focused agent when a pane is removed
- Start the owner a user-created companion brings into view
- Draw a frame's panes from the layout its selection came from
- Make Markdown header text selectable
- Release held subagent reports when a turn ends in an error



## 1.42.0 - 2026-11-24

### Added
- Parse user inputs in prompt text
- Ask for a library prompt's user inputs in one sheet
- Duplicate a library prompt


### Documentation
- Document user inputs on library prompts
- Rewrite release skill around the release workflows


### Fixed
- Close an orphaned inputs sheet from the repaint poll
- Mount the prompt inputs sheet in Root
- Mount the broadcast sheet in Root
- Mount the autopilot decision sheet in Root



## 1.41.1 - 2026-11-20

### Fixed
- Require an answer before a question card submits
- Log a question's outcome once



## 1.41.0 - 2026-11-17

### Added
- Timestamp knot.log and log window and adapter lifecycle


### Fixed
- Stop a closed workspace window's agents
- Gate the log stamper to Unix



## 1.40.0 - 2026-11-17

### Added
- Answer an agent's questions in the conversation


### Fixed
- Negotiate the MCP protocol version on initialize
- Reuse MCP handover terminals and clean up leftovers
- Validate Origin on MCP requests



## 1.39.0 - 2026-11-16

### Added
- Tell senders when an agent they briefed is reset
- Open an agent's config files from its menu
- Schedule and idle policy vocabulary for agents
- Start scheduled agents from an app-level ticker
- Stop agents that have been idle for their period
- Schedule and idle controls in the editor, settings and sidebar
- Port the Swift FuzzyScorer and rank @ mentions off the render path
- Add Find File, a fuzzy file finder for the selected agent
- Show which dashboard agents can take a prompt, and a status summary
- Send a quick prompt from a dashboard card


### Changed
- Keep the tool catalog's formatting intact
- Word the status summary through t_count


### Documentation
- Add brew trust step to Homebrew install (#314)


### Fixed
- Launch agy with --process-per-session so Knot's MCP server attaches
- Let agy's MCP client attach Knot's tools
- Agree counted strings with their number
- Route a found path by view mode, and build a missing composer
- Wait for the next run when a schedule is set after its time



## 1.38.0 - 2026-11-14

### Added
- Add Google Antigravity as an agent type
- Claim what agy has been checked to do
- Show the agy command that registers Knot's MCP server


### Fixed
- Gate Unix-only tests off Windows



## 1.37.0 - 2026-11-13

### Added
- Detect and send ACP steering for mid-turn prompts
- Steer a queued prompt into the agent's running turn


### Documentation
- Accept ADR-0006 gpui-base table columns
- Record the use of the _session/steering ACP extension
- Accept ADR-0007 ACP steering extension


### Fixed
- Recognise Claude's renamed usage limits
- Mask the Autopilot API key in Settings
- Drop zero-padding and zero units from the turn timer
- Center the sidebar row icons on their text
- Complete a Codex agent's skills behind `$`, not `/`
- Stop drawing a lone $ as a Codex skill token
- Let unused MCP servers be dismissed from what needs attention
- Keep a read send-message brief across a context reset
- Never count a task's goal or a gone sender as owed
- Stop Markdown tables breaking words while other columns have room
- Keep hyphenated words whole in Markdown table columns
- Say why a turn stopped when the agent ends it early
- Clear an MCP server's dismissal once it connects
- Hold Steer now while a permission is pending



## 1.36.0 - 2026-11-05

### Added
- Hold prompts until a session limit resets, with Send now
- Show Session limit for a terminal agent's usage notice
- Show the working turn's time and approximate tokens
- Show an agent's status in its compact sidebar tooltip
- Warn when a Codex agent nears its usage limit
- Name the agents using a persona, and link to them
- Group each agent's options and adapter, and check adapters for updates
- Let an agent tell Knot which worktree it is working in
- Submit a persona or prompt to Knot-Library
- Review a library submission and update items it has
- List an agent's earlier markdown files in the artifact panel
- Add configurable shortcuts for Personas, Prompts and Bench
- Name the file an artifact approval is for
- Let a plan step start its assignee fresh
- Save a sent prompt to the prompt library


### Documentation
- Record that agents report their working directory
- Accept ADR-0005


### Fixed
- Retry a just-past session reset in a minute, not tomorrow
- Draw a session limit in a bold, bright red
- Re-arm the limit scan on lift; let Input through
- Drop an agent's git state when its folder changes
- Clear an agent's working directory when it is deactivated
- Refuse resetContext while the assignee holds a task
- Retire a panel slot so its connect cannot outlive teardown



## 1.35.0 - 2026-10-30

### Added
- Add and edit prompts from the Insert Prompt list
- Show an earlier response's controls on hover
- Lock an agent out of agent messaging
- Show a link's URL while the pointer rests on it
- Show a session limit as its own red status
- Mark a locked agent in the Send prompt to menu
- Show which agents Autopilot reads, and turn it off per agent
- Find text in an agent's conversation
- Add OpenCode Zen and OpenRouter as Autopilot providers
- Take a notification click to its agent


### Documentation
- Name the title-bar exception's reach and its window list
- Note ADR-0004's assumption that on-screen text paints every frame
- Say plainly that the passing stdin test exits at once


### Fixed
- Start an agent restarted from its row
- Let an unfocused window keep the click that activates it
- Open the prompt editor larger and resizable to fit the form
- Start an activated agent that has no session
- Forget the start claim when a restart removes the session
- Repaint when an agent's status text or state changes off the UI thread
- Repaint the Command Center when the agent store changes
- Attach plan edges to their cards and fit card labels
- List a submodule's files for the @-file lookup
- List each conflicted path once
- Redraw the Prompts window when a prompt is saved from anywhere
- Let create-worktree put the worktree where asked
- Redraw the Bench window too when a prompt is saved
- Give the status palette a light and a dark shade set
- Carry the source's whole setup into a forked agent
- Fork the session only when the type is unchanged
- Drop settings that nothing reads
- Refuse worktreePath without createWorktree
- Say why an agent awaits input, and stop flagging replies that ask nothing
- Drop a link's URL once its link is no longer drawn
- Refuse a locked sender's broadcast with the reason
- Keep eligible's doc on eligible; restate the sender requirement
- Drop an Autopilot result that lands after it was turned off
- Count a reply's find matches in the text it shows
- Count find matches in footnotes as they render


### Performance
- Skip a reply's highlight pass while no find is open



## 1.34.0 - 2026-10-17

### Added
- Add a checklist artifact to the agent model
- Add show-checklist and get-checklist
- Show the checklist in the artifact panel


### Fixed
- Give each replaced checklist a new revision
- Declare show-checklist's item schema and clean its text
- Keep checklist answer fields in step with the store



## 1.33.0 - 2026-10-16

### Added
- Count issues and OpenSpec changes on the Changes row
- Recover Claude Code and Gemini stdio launches


### Changed
- Split the panel connect path out of panel_session


### Fixed
- Show the shortcut list in the settings Keyboard tab
- Group the Personas toolbar buttons at the left
- Keep a duplicated passive agent from starting
- Keep the gh status out of a report's filed diagnostics
- Keep a restored conversation's real timestamps
- Never save a restored session's times over themselves empty
- Let placeholder and unreadable entries veto a launch


### Performance
- Count the Changes row without cloning the caches



## 1.32.0 - 2026-10-15

### Added
- Run Autopilot for panel agents and show it in the conversation
- Localize the Autopilot action labels and descriptions
- Re-open workspaces that were open at quit
- List an MCP server's tools over stdio or HTTP
- Show each MCP server's tools in the MCP servers section
- Scrub logs before a bug report publishes them
- Name scrubbed log copies in the browser fallback


### Documentation
- Add autopilot documentation page


### Fixed
- Notify again when an agent re-enters Awaiting input
- Set TERM and COLORTERM in agent terminals
- Do not start a passive agent when it is created
- Show a moved agent in its open destination workspace
- Keep agent sections beside the artifact panel, drop read nudges
- Answer pending permission requests when a turn is cancelled
- Queue concurrent permission requests instead of replacing them
- Keep session ids and tool arguments out of the logs
- Report a failed roster write by error category only
- Log a failed roster write without the error
- Log the failed roster write with a fixed message
- Rebuild when a locale file changes



## 1.31.0 - 2026-10-14

### Added
- Detect OpenSpec changes in subfolders


### Documentation
- Document behaviour changed by the open release PRs


### Fixed
- Keep a reply's parsed height when it scrolls away
- Keep a reader's place when Knot sends a prompt
- Keep the model picker wide and out of text selection
- Open Report an Issue in its own window
- Run adapter version check on a tokio runtime
- Stop the composer scrolling past its last line
- Open Zed through its CLI so the folder actually opens
- Let Send prompt to reach inactive agents



## 1.30.0 - 2026-10-13

### Added
- Add classification, dispatch matrix, and LLM-call crate
- Trigger autopilot classification on completed-turn hooks
- Wire autopilot effects into the workspace window and settings pane


### Documentation
- Document the Autopilot decision loop



## 1.29.0 - 2026-10-12

### Added
- Add {{clipboard}} prompt variable
- Describe {{clipboard}} and warn about it in startup prompts
- Capture clipboard before expanding a library prompt into a target range
- Store the Insert Prompt shortcut and its picker strings
- Add the configurable Insert Prompt shortcut, default ⌥⌘I
- Add the composer's Insert Prompt picker


### Documentation
- Place Knot logo in header and landing page
- Expand installation guide
- Record Pages verification
- Backfill documentation site with guides and references
- Archive GitHub Pages documentation change
- Match documentation typography to Knot
- Add light dark and system themes
- Match Knot heading and code fonts
- Document Insert Prompt, its shortcut and {{clipboard}}
- List prompt variables and Insert Prompt in agents.md


### Fixed
- Restore dark mode select contrast



## 1.28.0 - 2026-10-11

### Added
- Add the knot-library crate
- Add insert_persona and insert_prompt
- Add the saved-locations collection
- Add import::library
- Add the Library import source
- Turn the Import window's sections into tabs


### Fixed
- Keep the panel timestamp row laid out while ⌘ is released
- Drop a needless borrow flagged by clippy
- Parse kinds as the real index.json object shape
- Update menu expectations



## 1.27.0 - 2026-10-10

### Added
- Drag an agent row to reorder the workspace sidebar
- Show panel message timestamps only while ⌘ is held



## 1.26.0 - 2026-10-10

### Added
- Move Personas, Prompts and Bench into their own windows



## 1.25.0 - 2026-10-09

### Added
- Mark agent shells with KNOT_AGENT; hermetic PTY tests


### Documentation
- Point links at Knot-App


### Fixed
- Bound the output drain in every subprocess runner
- Bound the workspace window's runtime teardown
- File bug reports on Knot-App



## 1.24.1 - 2026-10-08

### Fixed
- Stop kill reading a negative group id as an option


## 1.24.0 - 2026-10-08

### Added
- Keep the agentInfo an agent reports on initialize
- Show which ACP agent and version a session runs
- Record when an agent last went idle
- Show the state and last-message time on the status dot
- Attach screenshots to a bug report or feature request
- Reply to an agent response from its action bar
- Offer Always Allow in the permission prompt
- Send an issue or change to one agent as a prompt
- Turn the Pull Requests view into a tabbed Changes view
- Resolve a folder's toplevel, common dir and remote URL
- Parse a GitHub repo slug and list open issues
- Add issue filter for the Issues tab
- Scan a working tree's un-archived OpenSpec changes
- List a workspace's issues and OpenSpec changes in the Changes view
- Shimmer a tool call's title while it runs
- Add MIT terminal crate with a GPUI view
- Check and install ACP adapter updates on demand


### Fixed
- Keep the gpui-terminal bump's lockfile change to one entry
- Left-align the bench popover's rows
- Stop the scroll-to-latest click reaching the row beneath it
- Show a scrollbar on every scroll region
- Rule off the agent header from the pane below
- Start a deactivated agent a task is dispatched to
- Scroll the slash lookup to follow the keyboard selection
- Copy every setup field when duplicating an agent
- Workspace shortcuts raise open windows only, from the Window menu
- Answer permission requests by option kind, not position
- Keep each benched agent rather than one per folder
- Shimmer the compact tool-call summary while its run is live
- Open Zed when not already running
- Reformat open_in.rs to match the pinned rustfmt


### Changed
- Run Knot's terminal on gpui-terminal


### Documentation
- Supersede ADR-0002 with the 0.7.0-based gpui-base fork



## 1.23.0 - 2026-10-02

### Added
- Read Codex's MCP listing
- Show a relative timestamp on each prompt and response


### Fixed
- Open Zed in a new window instead of reusing one
- Bump gpui-kit pin for Shift+Enter submit-chord newline fix
- Show the timestamp tooltip in local time, not UTC
- Shrink the message timestamp label below text_xs



## 1.22.1 - 2026-09-29

### Changed
- Read keeps_mcp_query from the agent-type roster


### Fixed
- Show replayed harness messages as notices, not user prompts
- Register a resumed agent from its connection



## 1.22.0 - 2026-09-29

### Added
- Pass agent options to the Codex, OpenCode and Gemini adapters


### Fixed
- Hold each agent to its own knot ID
- Never refuse a connection its own agent ID
- Resume Codex agents, and register when a resume falls back
- Keep non-string developer_instructions ahead of Knot's



## 1.21.0 - 2026-09-29

### Added
- Send knot instructions and persona through each agent's system channel
- Toggle the artifact panel from View > Artifacts and ⌥⌘A


### Fixed
- Reopen a closed artifact panel and act on its artifacts
- Keep the newest markdown read and drop a lone section's close



## 1.20.0 - 2026-09-29

### Added
- Attach logs to a bug report and keep its description fixed
- Report a bug or a feature request from Help > Report an Issue


### Fixed
- Wire Close Window, Minimize and Zoom
- Keep the MCP server running when the manager window closes
- Start Claude panel sessions in Auto mode like the CLI
- Wire Help > Knot Help to the app's page
- Outline the Pull Requests search field in the separator color
- Pass Claude's agent options to its ACP adapter



## 1.19.2 - 2026-09-29

### Fixed
- Resolve an agent's persona from its persona_id



## 1.19.1 - 2026-09-28

### Fixed
- Scroll the workspace manager's workspace list
- Use a ghost trash button to delete a workspace
- Show where a dragged workspace row will land
- Use a text-cursor icon for renaming a workspace



## 1.19.0 - 2026-09-25

### Added
- Add search, filters, sort and list actions to the Pull Requests view
- List the navigation shortcuts in the View menu
- Separate Enter Full Screen from the View menu's submenus
- Keep the View menu's workspace list current from the manager
- Add the prompt library and startup prompts to settings
- Expand prompt variables and resolve startup prompts
- Queue the startup prompt behind a fresh session's registration turn
- Bench an agent and deploy bench entries from the sidebar
- Port the bench dropdown to the New Agent button
- Add the Startup Prompt control to the agent editor
- Add Prompts and Bench tabs to Settings
- Offer library prompts in the slash lookup
- Write the log as JSON Lines with the writer's pid
- Add a New Agent shortcut and File menu item
- Show the sidebar's shortcuts while ⌘ is held
- Remove a queued prompt from the queue when it is taken
- Make ⌘1-⌘9 select agents and ⌥⌘1-⌥⌘9 select workspaces


### Fixed
- Draw git panel diffs in monospace with hunk headers
- Theme the git panel's commit window
- Carry a bench entry's startup prompt through create-agent



## 1.18.0 - 2026-09-25

### Added
- Add configurable navigation keybindings
- Add a jump-to-bottom keybinding
- Colour open pull requests by why they can or cannot land
- Record how each agent type reports subagents
- Recognize a delegation from either feed
- Hold every agent's subagents in one registry
- Carry a tool call's raw input and metadata
- Wire both subagent feeds into one registry
- List subagents beside processes in the section
- Count both kinds in the processes header
- Get a subagent change onto a frame
- Report a bug from the Help menu
- Keep the conversation on restart when restore is on


### Changed
- Split the processes pane by concern


### Documentation
- Retire HANDOFF.md into path-scoped rules


### Fixed
- Pin the Keyboard tab's header and actions, accent held modifiers
- List a pull request several agents opened once
- Show a pull request the forge cannot find as not found
- Show the prompts a loaded conversation replays
- Colour Codex full-access permission mode as dangerous
- Open a loaded conversation at its newest message
- Restore panel conversations on relaunch
- Read the send chord when Enter arrives, not when the composer is built



## 1.17.1 - 2026-09-24

### Fixed
- Build the model and effort dropdowns from the panel session



## 1.17.0 - 2026-09-24

### Added
- Scroll and search the panel model picker
- Drop merged pull requests from the list after a day
- Artifact panel layout arithmetic and per-agent arrangement
- The artifact panel container


### Changed
- Keep the selector fields inside the struct's column
- Bind the store lock before persisting expired records


### Documentation
- State the timing rule as a property, not a shape
- Generalize the off-thread rule, and drop a note that dated itself


### Fixed
- Route ACP panel status through the activity tracker
- Land the tracker's store write on a frame, and dedupe on what was reported
- Removing a pull request no longer opens it
- Stop a teammate's request preempting an agent's task
- Schedule a frame when a pull request passes the window



## 1.16.0 - 2026-09-23

### Added
- Build the panel composer on Editor, not Textarea
- Add the composer scanner
- Paint the composer's styled runs
- Match and enumerate files for @ mentions
- Complete @ file mentions in the composer
- Give an attachment a place in the prompt
- Share the settings surface copy-on-write
- Add a streaming, cancellable shell runner
- Run a shell command from the panel with a ! prefix
- Add the typed MCP server inventory
- Run and read an agent's MCP listing
- Record each agent type's MCP list and handover commands
- Schedule MCP probes and land their results on a frame
- Draw the MCP servers section in a Panel agent's pane
- Hand the user their agent's own MCP flow
- Pair the MCP and processes sections as an accordion
- Add the typed subagent record


### Changed
- Split the panel composer by concern
- The settings window edits the shared surface
- The workspace window reads the shared surface
- The last snapshots read the shared surface


### Fixed
- Resolve the terminal font family once per configured name
- Focus the terminal surface when a shell agent is selected
- Drop recorded pull requests whose agent is gone
- Imports write the current settings, not a caller's copy
- Read a listing that a CLI writes to stderr



## 1.15.0 - 2026-09-23

### Added
- Swap the turn-in-progress animation for the pulse artwork
- Let the application name the git it runs
- Number a duplicated agent instead of suffixing "(copy)"
- Show the bound keystroke on the permission prompt buttons
- Add path-scoped file_diff
- Add git panel state and section grouping
- Add the git panel's work-tree relevance filter
- Add git panel reads, actions and watch lifecycle
- Render the git panel and wire it into the workspace window
- Apply the chosen appearance mode
- Name a new agent after its folder, and ask for the folder sooner


### Changed
- Host the workspace name dialog in the shared dialog layer
- Drop the panel's vestigial 120ms indicator repaint
- Make the claim-to-spawn gap empty, not merely safe
- Move the folder-name rule out of the agent store


### Documentation
- Correct why gh is resolved before it is spawned
- Record the off-thread-results rule and its four breaks


### Fixed
- Locate gh outside the launchd PATH
- Decide the scroll-to-latest control from the tail row
- Deliver a preference change to the windows already open
- Summarize the processes section instead of counting forever
- Take the gh availability probe off the render path
- Repaint when an unselected panel agent changes state
- Stop the grid scan benchmark failing the gate at random
- An unbound Settings can no longer write to the real store
- Release the process sampler's claim on unwind
- Seed the diff list with a uniform row height
- Draw diff line text from theme tokens, not the fixed palette
- Use the computed line box for the diff row height hint
- Resolve a pending slot even when the work unwinds
- Stop the watch tests counting their own setup events
- Stop requiring an optional ACP field to find a config option



## 1.14.0 - 2026-09-23

### Added
- Recognize pull request URLs in agent output
- Read pull request state through the gh CLI
- Persist recorded pull requests as a seventh document
- Watch both agent kinds for pull request URLs
- Add the Pull Requests view and its state cache
- Colour each pull request row by its state
- One window per workspace, Command Center and manager
- Name the workspace in its window's title bar
- Supervise the server with state, probing and backoff
- Show and announce the MCP server's supervised state
- Add the animated working-indicator asset and its recipe
- Animate the app icon as the conversation's working row
- Add the log entry model, writer task and rotation
- Log requests, tool calls and the server's own lifecycle
- Write a periodic heartbeat carrying the server's vitals
- Resolve the MCP log directory and hand it to the server
- Reveal the prompt copy control on hover
- Read an agent's descendant tree and terminate one process
- Resolve an agent to the process Knot spawned for its session
- Sample an agent's process tree off the render path
- Show an agent's processes in its pane, and act on one
- Split workspace UI state into its own document
- Write workspace arrangement without rewriting the roster


### Changed
- Split agent_editor's mod.rs into fields, window, submit and pickers
- Split panel_state's mod.rs into message, state and fold
- Split panel_view's mod.rs into style, callbacks and render
- Split settings_window's mod.rs into tab, window and render
- Split about_window into build_info, window and pane
- Split workspace_window's mod.rs into named siblings


### Documentation
- Make "mod.rs declares, it does not implement" a standing rule
- Treat the six legacy mod.rs files as a backlog, not exceptions
- Record the mod.rs backlog as done, and what splitting it taught


### Fixed
- Keep a restored window on an attached display
- One Enter Full Screen, and a reachable Window menu
- Scroll the Command Center's grid instead of clipping it
- Scroll the workspace window's dashboard too
- Focus the prompt input when a Panel-mode agent is selected
- Compare the log directory's name case-insensitively
- Cap the prompt cluster, not the bubble inside it
- Confirm a process copy, and name the terminate button
- Paste into the terminal pane with cmd-v
- Keep the historical workspace UI-state defaults



## 1.13.0 - 2026-09-22

### Added
- Route the settings window's text through the catalog
- Route the menus, tabs and settings title through the catalog
- Route the dialogs' text through the catalog
- Route the last of the app's text through the catalog
- Add a copy button to rendered code blocks
- Activate a deactivated agent on a direct message
- Add the panel slash lookup registry
- Complete slash commands in the panel prompt
- Read subagent definitions and Skwad preferences
- Add the Import tab to the settings window
- Add registry fields to agents and bench templates
- Project live agents and bench templates into a registry
- Add the task graph, its state machine and dispatch gate
- Widen list-agents and add describe-agents
- Add plan-tasks, dispatch-task, complete-task, task-status
- Add description, capabilities and cost controls to the agent editor
- Draw the committed plan as a diagram in the agent panel
- Ship an Orchestrator persona describing the method
- Split the settings store into per-collection documents
- Give the menu bar its platform key equivalents
- Take the Agents menu's shortcuts from the Swift reference


### Changed
- Confirm workspace deletion through the shared alert dialog
- Report the errors these actions were swallowing
- One confirmation builder, one workspace lookup, one count type
- Validate the agent editor's form in one place
- Name the dashboard callbacks, the folder label and the sh fixture
- Write the transcript scan once
- One picker builder for the settings panes
- Split the agent editor's render into its rows
- Make the Open In… applications an enum
- Split the workspace manager's render from its state
- Split the personas pane's row out of its render
- Split the last two long renders
- One roster for the agent types, read from six crates
- Give the repaint poll a name and split its side effects
- Split the workspace window's render into its parts
- Split the application's bootstrap into its three jobs
- Move Import out of settings into its own window
- Move the tool catalogue and dispatch to catalog.rs
- Collapse the one-line setters through update()
- Build every window from two shared builders
- Parse provider entries with typed Deserialize


### Documentation
- Bring the structure rules back in line with the code


### Fixed
- Remember settings, associate agent with workspace
- Repaint the panel when a queued prompt is picked up
- Self-heal on unknown MCP session id
- Render declared single-line rows as one line
- Stop the command center running git on the render path
- Refresh settings snapshot after agent editor closes
- Put imports into the live store and always report the outcome
- Redraw every window when an import completes
- Move Fork Agent off cmd-f, leaving the find key free



## 1.12.0 - 2026-09-22

### Added
- Add an Agents menu to the application menu bar
- Show the working indicator on the sidebar row and dashboard card
- Delete queued messages and show retry as an icon
- Edit a queued message in the composer
- Adopt the macOS system palette for app chrome
- Add the sidebar background context menu
- Add t_with for localized text with a value in it
- Warn before quitting while agents are working
- Operate the workspace name dialog from the keyboard
- Preview each font picker in the family it names
- Replace the About alert dialog with a window
- Copy build details by clicking them, and credit Skwad
- Swap the UI and title font roles, with a load-time migration
- Render Markdown headers in the title font
- Persist per-agent Panel session setup
- Collapse a turn's tool calls into one summary line
- Actually raise the desktop notifications the spec requires
- Make the workspace sidebar resizable


### Changed
- Delete orphaned source files and dead diff classifier
- Split the tests grab-bag by subject
- Split workspace_window into per-concern modules
- Split settings_window into one module per tab
- Enforce the file-size limit, drop the crate-wide dead-code allow
- Replace std Mutex with parking_lot to delete the poisoning split
- Cut the registration prompt to what agents act on
- Give every module explicit imports, drop the glob prelude
- Make the settings vocabularies enums, not strings


### Documentation
- Base PRs on develop and merge with a merge commit
- Derive the worktree path from the checkout root
- State the worktree convention in AGENTS.md and the .agents skills
- Update every remaining reference to the renamed make targets
- Correct the embedded-font doc comment for the swapped roles


### Fixed
- Scroll the persona picker and drop deleted personas
- Focus the workspace window root so the Agents menu enables
- Drop the working indicator from the sidebar agent row
- Deliver the font panel's choice to the settings window
- Stop leaking adapter processes, memory and git subprocesses
- Gate the macOS-only palette math by cfg, not by a blanket allow
- Gate the Rgba import with the code that uses it
- Queue the inbox nudge instead of prompting over a live turn
- Gate the macOS-only imports the explicit-import pass left bare



## 1.11.0 - 2026-09-21

### Added
- Virtualize the agent content panel
- Add tool call status icons
- Add working indicator
- Queue panel prompts while agents are busy
- Queue panel prompts during responses
- Use icons for queued prompt controls


### Documentation
- Document feature PR preflight


### Fixed
- Pad virtualized panel rows, not the list
- Resolve adapters on a GUI-safe PATH
- Spawn ACP adapters and installs on the merged PATH
- Collapse long tool call titles
- Auto-install Codex ACP adapter
- Keep bottom selector menus clickable
- Sync panel working status
- Make panel selector options clickable
- Left-align popup menu labels
- Format all the things
- Clear delivered panel prompts from queue
- Name queued prompt delivery result
- Add panel stop button
- Use icons for panel controls
- Style panel stop control
- Use solid stop glyph
- Preserve panel stop implementation
- Compact queued panel messages
- Push queued controls to row edge
- Track queued prompt delivery state
- Release panel state before queued delivery
- Render context usage indicator



## 1.10.0 - 2026-09-19

### Added
- Scaffold Cargo workspace and skwad-git runner
- Porcelain v2 status and unified-diff parsing
- Combined diff stats via numstat + untracked lines
- Staging, commit, and discard operations
- Branch name and ahead/behind queries
- Wire GPUI Kit for the window shell (closes task 1.5)
- Worktree detection, creation, and path suggestion
- Filesystem repo scan with debounced watch
- Durable settings store
- Conversation history providers and cache
- Persona CRUD, lookup, and restore-defaults
- Agent lifecycle port
- Local MCP HTTP server port
- Agent-to-agent message queue port
- MCP tool catalog implementing the mcp-tools spec
- Start the local MCP server with the real tool catalog
- Debounced directory watch with pause/resume
- Shell command builder for agent terminal launch
- Port activity detection state machine and tracker
- Add agent hook parsing
- Wire agent hook routes
- Restore persisted agents
- Persist agent mutations
- Route hooks through trackers
- Create agent worktrees
- Add session bridge
- Add PTY transport
- Wire PTY session events
- Inject registration prompts
- Track HTTP sessions
- Render restored agent layout
- Select and filter workspaces
- Attach a terminal session to the selected agent
- Share one AgentStore between the shell and the MCP catalog
- Render the agent state badge in agent rows
- Send commands to attached terminals
- Surface delivered MCP messages
- Show unread MCP message counts
- Wire terminal status events to agents
- Inject idle inbox checks
- Surface awaiting-input notices
- Add usable workspace and agent management UI
- Add workspace manager window
- Restore last conversation on layout restore
- Raise desktop notifications on awaiting-input
- Add a General settings window
- Add a tab strip to the settings window
- Fill in the Coding settings tab
- Fill in the Personas settings tab
- Add Autopilot settings scalars and tab
- Add Voice settings scalars and tab
- Fill in the MCP settings tab
- Fill in the Terminal settings tab
- Embed Inter and a blue accent color
- Switch UI font to Manrope; tighten spacing; scroll settings panes
- Redesign the settings window per feedback
- Settings window polish pass
- Switch UI font to Adamina; wrap MCP command instead of scrolling
- Propose the Dashboard port, add its launcher and a titlebar icon
- Add the workspace and Command Center agent dashboards
- Parse PTY output into an alacritty_terminal grid
- Render a live terminal grid in WorkspaceWindow
- Resize the terminal grid/PTY to match the content pane
- Dispatch keyboard input to the focused terminal
- Dispatch mouse clicks/scroll to mouse-aware terminal programs
- Route terminal title changes into the agent store
- Write OSC 52 clipboard requests to the OS pasteboard
- Text selection and copy in the terminal grid
- List every Swift-supported coding agent in the New Agent dialog
- Select the new agent on creation; match the Swift terminal header
- Restore Manrope, add JetBrains Mono, unify the workspace header
- Scaffold ACP client crate
- Add ACP adapter registry and launch-path branching
- Add view_mode and acp_session_id to Agent
- Add AcpSession for Panel-mode ACP connections
- Add acp-updates tracking source
- Add panel_state module folding ACP updates into panel state
- Populate adapter registry, fix 3 wire-format bugs found live
- Wire Panel-mode GPUI UI into the workspace window
- Add prompt input to the Panel view
- Auto-install a missing ACP adapter on first Panel use
- Add ACP agent panel UI
- Add tool-call kind icons to panel message list
- Add response action bar and track toggle to agent panel
- Add agent panel input-area control bar
- Implement ACP's stabilized Session Config Options
- Add right-click context menu for agent-list rows
- Fix agent panel feedback (effort, markdown, paste, send key)
- Color permission modes and add keybindings
- Panel-only launch for non-shell agents, drop the toggle
- Show each agent's type in the sidebar row
- Give each agent type an icon and its own line in the sidebar
- Report what a connecting agent is waiting on
- Color the header diff stat and localize its noun
- Bind the standard macOS menu shortcuts
- Open a workspace by double-clicking its row
- Remember each workspace window's position and size
- Color the dashboard cards' diff stats, and offer a connect retry
- Uniform dashboard cards, and close a companion when its shell exits
- Quit on Ctrl-C from the launching terminal
- Model the agent context menu as ordered entries with dividers
- Let the agent editor open pre-filled from an existing agent
- Render an agent's markdown file, and add the Open In targets
- Complete the agent context menu against the Swift reference
- Tell agents how to work with their knot
- Deliver the idle-time inbox nudge agents were never getting
- Collapse finished tool calls to their header
- Label every agent row detail line with an icon
- Add Zed to the Open In submenu
- Colour and font a tool call card by its state
- Add agent activation modes


### Changed
- Split oversized modules into submodules for the file-size limit
- Scope open_in's Command import to macOS


### Documentation
- Settings spec
- Note the discovery watcher-teardown fix
- Note the Access-event feedback-loop fix
- Describe Rust GPUI application
- Note character-palette pattern in UI conventions
- Update worktree convention path
- Require worktrees for all code changes, no exceptions
- Hand-off notes for acp-only-agent-launch open items
- Rewrite the hand-off for the current state of the branch


### Fixed
- License
- Tear down the old watcher synchronously
- Ignore Access events to stop a Linux-only feedback loop
- Target UI in OpenSpec config
- Validate companion agents
- Reclaim stale sessions
- Give the shell a tokio runtime for terminal sessions
- Refine workspace manager windows
- Transparency on the app icon
- Copyright symbol
- Sync the Base theme layer after overriding font/accent
- Recompute legacy ThemeTokens after overriding colors
- Icon visibility, MCP command scroll, URL copy button
- Polish settings window layout and use native font panel
- Stop personas title/border drift and fix native font panel
- Polish the new agent dialog
- Remove redundant window titles and title bar seam
- Fix invisible choose-character icon
- Validate the new agent dialog before submit
- Match the Swift reference for the agent dialog and list row
- Use blue for the awaiting-input state dot
- Workspace window title, color seam, and agent cell polish
- Gate Duration import to macOS, matching its only usage
- Fix terminal font, stale rendering, sidebar clipping, and shell-start truncation
- Measure real terminal cell size instead of guessing
- Wait for the shell to go quiet, not a fixed delay, before sending the init command
- Move the new-agent/dashboard toolbar to the sidebar header
- Polish the New Agent dialog
- Scroll the New Agent dialog's content instead of pushing the buttons off-window
- Strip host-terminal env vars from spawned agent shells
- Split header into sidebar/content columns; start all agents on open
- Two-column header layout, robust terminal font resolution
- Revert app-wide default back to Adamina; Manrope stays scoped
- Make font-panel Target type cross-platform
- Gemini adapter needs --skip-trust, fail closed on connect hang
- Stop discarding the adapter subprocess's stderr
- Show the user's own prompts in the Panel conversation
- Stop nil-agent MCP sessions from evicting each other
- Change default MCP port to 8767 to avoid Skwad conflict
- Avoid terminal args in ACP launches
- Target UI in OpenSpec config
- Scope permission shortcuts
- Wire knot MCP server into ACP sessions, drop dead CLI path
- Correct mcpServers schema, breaking opencode/gemini ACP
- Prefix request/response logs with adapter program name
- Read tool-call results from the content array
- Let the panel conversation scroll and wrap
- Repaint on panel phase changes and persist agent removal
- Name the tool schema field inputSchema, per MCP
- Stop the panel overflowing its pane and overlapping its text
- Size panel markdown by cascade, fixing overlapping text
- End the turn from the session/prompt response
- Give each config selector its own open state, and cache git stats
- Defer context-menu dialogs past the menu's own dismissal
- Auto-grow the prompt box instead of pinning its height
- Keep the agent header inside the pane at narrow widths
- Render tool output in the real mono font, and add panel affordances
- Order the app and its windows front on open
- Render the dialog layer, so confirmations actually appear
- Read the permission request's nested toolCallId
- Title the manager window so the Window menu lists it
- Fall back to any window when opening the About dialog
- Publish the panel slot before the registration turn
- Show the session when a sidebar row is picked, and centre the traffic lights
- Open the About dialog after the menu dispatch returns
- Show a refused prompt in the agent panel, not just on stderr
- Stop showing "Getting stats…" for a folder that isn't a repo
- Refresh personas in the agent editor and guard in-use deletes
- Name the MCP server the knot tools come from
- Give the settings window's MCP URL its /mcp path
- Keep "New Companion…" from creating a non-shell companion
- Put the dashboard at the top of the agent list
- Point the collaboration prompt outward
- Use a switch for the agent activation control


## [1.9.0] - 2026-04-03

### Added
- Cmd-Shift-P to add permissions to a folder (Claude only)

### Changed
- Use status for header title

### Fixed
- N/A

### Removed
- N/A


## [1.8.2] - 2026-03-25

### Added
- N/A

### Changed
- Check inbox prompt message

### Fixed
- Codex launch command fix

### Removed
- N/A


## [1.8.1] - 2026-03-16

### Added
- Cmd+` to cycle through workspaces

### Changed
- Allow editing agent type and persona on existing agents

### Fixed
- Conversation title no longer picks up "check your inbox" injected messages
- Cmd+1-9 now exits Command Center and switches to workspace
- Codex launch command no longer breaks on apostrophes in system prompt

### Removed
- N/A


## [1.8.0] - 2026-03-11

### Added
- Dashboard views (global and per-workspace) showing agent status, recent activity, and quick actions
- MCP tools for agents to list bench and deploy bench agents
- Restart workspace

### Changed
- N/A

### Fixed
- N/A

### Removed
- N/A


## [1.7.0] - 2026-03-04

**Personas** — Give your agents personality. Assign a persona when creating an agent to influence its coding style and philosophy. Want a TDD purist? Pick Kent Beck. Need raw performance focus? Go with John Carmack. Knot ships with 6 built-in personas from legendary engineering minds, and you can create your own. Agents can also attach personas when they create new agents via MCP. Personas work with any agent that supports system prompts (Claude, Codex).

**Bench** — Save your favorite agent configurations and deploy them instantly. Right-click any agent to add it to the bench, then drag it into any workspace to spin up a pre-configured agent in seconds. Great for reusable setups you reach for often.

### Added
- Bench
- Personas
- Codex: conversation history and resume/fork support
- Gemini: conversation history and resume support
- Copilot: conversation history and resume support

### Changed
- Improved text injection method
- Codex: system prompt injection via `developer_instructions`

### Fixed
- Voice input: transcript loss during long dictation (Apple speech recognizer silent resets)

### Removed
- Recent agents


## [1.6.0] - 2026-03-01

### Added
- Claude: detect when agent is prompting user. Shows new "Blocked" status (red dot on agent and workspace)
- Claude: add keep conversation option when forking an agent
- Claude: plugin with slash commands (/list-agents, /send, /check, /broadcast, /worktree, etc.)
- Claude: conversation history with resume capability
- Codex: hook handler for activity detection (working/idle status)
- Desktop notifications when an agent needs attention (with click-to-navigate)
- File finder (Cmd+P): fuzzy search to open files from the agent's working directory
- Markdown preview: two-phase panel — view mode (Approve/Review buttons) then review mode (comment popup on selection)
- Markdown preview: font size controls (A▼/A▲) in title bar 
- Mermaid diagrams: new `view-mermaid` MCP tool for agents to display flowcharts, state, sequence, class, and ER diagrams
- Autopilot: LLM-based tri-classification of agent messages (completed/binary/open) with configurable actions per category (mark, ask, auto-continue, custom prompt)

### Changed
- Sidebar/header: show agent's actual working directory (from hook-reported cwd) with branch indicator when it differs from base folder
- Claude: hook-based activity detection replaces terminal output parsing for more accurate status
- Claude: registration now uses hooks instead of MCP call on startup
- "Open In..." uses agent's actual working directory (Claude tracks working directory)
- Compact agent sidebar mode

### Fixed
- N/A

### Removed
- N/A


## [1.5.0] - 2026-02-12

### Added
- Markdown panel comment feature: select text and add comments that are injected into the agent terminal

### Changed
- Shell agents are now hidden from MCP list-agents results
- Companion agents are only visible to their owner in MCP list-agents
- Companion agents can only exchange messages with their owner

### Fixed
- Sending messages to shell agents now returns a clear error
- MCP server error in Codex

### Removed
- N/A


## [1.4.2] - 2026-02-10

### Added
- Option to relocate companions when change directory of main agent

### Changed
- N/A

### Fixed
- Startup time fix (especially when using shell agents/companions)

### Removed
- N/A


## [1.4.1] - 2026-02-08

### Added
- New Shell Companion menu item (Shift+Cmd+S) to quickly create a shell companion for the active agent
- Duplicate Agent (Cmd+D) and Fork Agent (Cmd+F) in Edit menu

### Changed
- Faster repository discovery
- Edit Agent now allows changing the folder/worktree (agent restarts automatically)

### Fixed
- Spurious activity detection on hidden terminals
- Auto-select first agent when switching to workspace with no active selection

### Removed
- Worktree creation from existing branch


## [1.4.0] - 2026-02-07

### Added
- Companion agents: create lightweight agents linked to an owner agent (automatically share screen with their owner)
- MCP tool `create-agent` supports companion agents with `companion` flag
- Markdown preview history per agent
- Cmd+W now closes the focused agent instead of the window
- Shell option in agent type picker for plain terminal without agent
- Optional shell command field when creating shell agents
- MCP tool `create-agent` supports optional `command` parameter for shell agent type
- Keep running in menu bar: hide to menu bar on Cmd+Q or close button, restore on click
- Drop indicator line in sidebar during agent drag and drop
- 3-pane layout: left half full-height + right side split top/bottom (auto-selected for 3 agents)

### Changed
- Reorganized menus to follow macOS conventions for single-window app

### Fixed
- Drag and drop agent reordering in sidebar (was moving wrong agent)
- Shell command now persisted and restored on app relaunch

### Removed
- N/A


## [1.3.0] - 2026-02-05

### Added
- File drop support: drag files onto terminal to inject their path
- MCP tool `close-agent` for agents to close agents they created
- Markdown panel auto-reloads when file changes on disk

### Changed
- Renamed MCP tool `show-markdown` to `display-markdown` with improved description
- Markdown panel is now per-agent: switching agents shows/hides the panel accordingly
- Inline registration for all supported agents (Claude, Codex, OpenCode, Gemini, Copilot)

### Fixed
- Context menu submenu flickering when terminal is active
- Markdown panel now reloads when file path changes
- Split pane now correctly collapses to single pane when removing an agent from a pane

### Removed
- N/A


## [1.2.0] - 2026-02-03

### Added
- Draggable split pane dividers for 2-pane and 4-pane layouts
- MCP tool `show-markdown` for agents to display markdown files in a panel

### Changed
- N/A

### Fixed
- N/A

### Removed
- N/A


## [1.1.0] - 2026-02-02

### Added
- Separate idle timeouts for terminal output (2s) and user input (10s)

### Changed
- N/A

### Fixed
- N/A

### Removed
- N/A


## [1.0.1] - 2026-01-31

### Added
- Agent recovery: help agents recover forgotten ID with folder matching
- Register agent context menu entry
- Move agent to workspace option in context menu

### Changed
- Improve send-message response to discourage polling
- Modernize to SOTA Swift patterns (view/logic separation)

### Fixed
- N/A

### Removed
- N/A


## [1.0.0] - 2026-01-28

### Added
- Workspace support for organizing agents
- Workspace-scoped MCP communication
- 4-pane grid layout mode
- Split vertical and horizontal layout modes
- Sparkle auto-update support
- Configurable default "open with" app and keyboard shortcut
- Comprehensive keyboard shortcuts
- Sidebar collapse toggle
- Broadcast message to all agents
- Close all agents option
- Clear agent keyboard shortcut (Shift+Cmd+C)
- Restart all menu option with confirmation
- Scroll wheel zoom in avatar editor
- Recent agent badges in empty state

### Changed
- Extended common source folder candidates list
- Extended avatar cropper zoom limits to 10%-2000%

### Fixed
- Focus pane when clicking visible agent instead of swapping
- Split pane implementation issues
- Settings organization
- Use zip instead of ditto to avoid resource fork corruption
- Notify terminal to resize when git panel toggles

### Removed
- N/A


## [0.9.0] - Initial Release

### Added
- Multi-agent terminal management with Ghostty and SwiftTerm engines
- Agent-to-agent communication via MCP server
- Git integration with status panel, staging, and commits
- Git worktree support for agent isolation
- Voice input with push-to-talk
- Custom agent avatars with image cropping
- Activity detection (working/idle status)
- Terminal state preservation when switching agents

### Changed
- N/A

### Fixed
- N/A

### Removed
- N/A
