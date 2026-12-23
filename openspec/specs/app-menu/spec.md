# app-menu Specification

## Purpose

Defines the application menu bar: which menus it carries, what each acts on,
when their items are enabled, and which keys they answer to. Distinct from
the in-app context menus, which act on whatever the pointer is over.

## Requirements

### Requirement: Standard menu items carry the platform's key equivalents

Every item in the menu bar that macOS gives a standard key equivalent SHALL
show that key equivalent, whether or not the behavior behind it is
implemented yet:

| Item | Key |
| --- | --- |
| File > New Workspace | ⌘N |
| File > Close Window | ⌘W |
| Edit > Undo | ⌘Z |
| Edit > Redo | ⇧⌘Z |
| Edit > Cut | ⌘X |
| Edit > Copy | ⌘C |
| Edit > Paste | ⌘V |
| Window > Minimize | ⌘M |
| Help > Knot Help | ⌘? |
| Knot > Settings… | ⌘, |
| Knot > Hide Knot | ⌘H |
| Knot > Hide Others | ⌥⌘H |
| Knot > Quit Knot | ⌘Q |

About Knot, Show All and Zoom SHALL have no key equivalent, because macOS
gives those three none.

Enter Full Screen SHALL NOT appear in this table, and Knot SHALL NOT declare
an item for it or bind ⌃⌘F. The View menu SHALL carry exactly one Enter Full
Screen item, the one macOS adds itself, which is enabled and works.

⌃⌘F is a key the platform reserves, and this specification already forbids a
Knot menu item from holding such a key: a menu item's key equivalent is claimed
by AppKit ahead of the window, so a Knot action on a reserved key takes it
rather than sharing it. The rule that moved Fork Agent off ⌘F applies here
unchanged.

macOS adds its item only when it does not find an equivalent one, and it judges
equivalence by the action behind the item rather than by its label - so a Knot
item it does not recognize is added beside rather than instead, which is how the
menu came to show the same command twice under the same key.

Leaving the item to the platform also leaves it the label that flips between
Enter and Exit Full Screen as the window changes, its translation into the
system's language, and its correct behavior on every window rather than only
the ones Knot opened. This is the one standard item Knot declares nothing for,
because it is the one the platform fully implements.

An item whose behavior is not implemented SHALL still show its key
equivalent, drawn greyed beside the disabled label. That is how macOS
presents a standard item an application does not currently offer, and it
distinguishes "not yet" from "never" - an item with a blank right column
reads as one the application does not have at all.

#### Scenario: A shortcut beside every standard item

- **WHEN** the user opens any menu in the bar
- **THEN** each of its items that macOS gives a standard key equivalent
  shows that key equivalent beside its label

#### Scenario: An unimplemented item still shows its key

- **WHEN** the user opens the File menu, whose New Workspace item has no
  behavior wired to it yet
- **THEN** New Workspace is disabled and ⌘N is drawn greyed beside it

#### Scenario: No invented shortcuts

- **WHEN** the user opens the Knot menu or the Window menu
- **THEN** About Knot, Show All and Zoom show no key equivalent

#### Scenario: One Enter Full Screen, and it works

- **WHEN** the user opens the View menu with a workspace window focused
- **THEN** exactly one Enter Full Screen item is listed, it is enabled, and
  choosing it puts that window into full screen

#### Scenario: The item comes back out of full screen

- **WHEN** a window is full screen and the user opens the View menu
- **THEN** the item reads Exit Full Screen, and choosing it returns the window
  to its previous size and position

#### Scenario: The full-screen key still works

- **WHEN** the user presses ⌃⌘F with a workspace window focused
- **THEN** that window enters full screen, and no Knot action intercepts the
  key

#### Scenario: The key reaches every window

- **WHEN** the user presses ⌃⌘F with the settings window focused
- **THEN** the settings window enters full screen

### Requirement: Agents menu

The menu bar SHALL carry an Agents menu offering the same items as the agent
row's context menu, in the same order and with the same grouping, per
`agent-list-ui`. Both menus SHALL be produced from one item set, so an item
added to either appears in both.

The menu SHALL act on the agent currently selected in the focused workspace
window's sidebar, and selecting an item SHALL do exactly what the same item
does from that agent's context menu, including any confirmation it asks for.

#### Scenario: The menu offers what the context menu offers

- **WHEN** the user opens the Agents menu with an agent selected
- **THEN** it lists the same items, in the same order and groups, as that
  agent's context menu

#### Scenario: An item does the same thing from either menu

- **WHEN** the user selects Remove Agent from the Agents menu
- **THEN** the same confirmation appears, and confirming removes the same
  agent, as selecting Remove Agent from that agent's row

### Requirement: Agents menu enablement follows the selection

Every item in the Agents menu SHALL be disabled when no agent is selected in
the focused workspace window, and SHALL become enabled as soon as one is.

An item that does not apply to the selected agent SHALL be shown disabled
rather than omitted. This differs from the context menu, which omits such
items: a context menu is read fresh at the pointer each time, while a menu
bar is navigated from memory, and items that move or vanish between
selections cannot be learned.

#### Scenario: No agent selected

- **WHEN** the user opens the Agents menu with no agent selected - on the
  dashboard, or in a workspace whose selection was cleared
- **THEN** every item is present and disabled

#### Scenario: An item that does not apply to this agent

- **WHEN** the user opens the Agents menu with a shell companion selected
- **THEN** Fork Agent, Duplicate Agent and Register Agent are present and
  disabled, in their usual positions

#### Scenario: Selecting an agent enables the menu

- **WHEN** the user selects an agent in the sidebar
- **THEN** the Agents menu's items that apply to it become enabled without
  the user reopening the window

#### Scenario: No workspace window

- **WHEN** no workspace window is focused - only the workspace manager is
  open
- **THEN** every item in the Agents menu is disabled

### Requirement: Agents menu submenus reflect current state

The Agents menu's submenus - the workspaces an agent can move to, and the
agent's markdown files - SHALL list what is current for the selected agent at
the time the menu is opened, not what was current when the window opened.

#### Scenario: A workspace added since launch

- **WHEN** the user creates a second workspace and then opens the Agents
  menu on an agent in the first
- **THEN** Move to Workspace offers the new workspace

#### Scenario: A markdown file shown since launch

- **WHEN** an agent displays a markdown file and the user then opens the
  Agents menu on that agent
- **THEN** Markdown Files lists it

### Requirement: The Agents menu's shortcuts come from the reference

No platform convention names a key for the Agents menu's items - they are
Knot's own - so the Swift reference is the source. The menu SHALL carry the
shortcuts it gives them:

| Item | Key |
| --- | --- |
| New Shell Companion | ⇧⌘S |
| Fork Agent | ⌥⌘F |
| Duplicate Agent | ⌘D |
| Restart Agent | ⌘R |
| Restart with New Conversation | ⇧⌘R |

Where the reference wants a key the platform has already spoken for, the
platform SHALL win, and no item of this menu SHALL hold a key the platform
reserves - including one the port has no item for yet. A menu item's key
equivalent is claimed by AppKit ahead of the window, so a Knot action on
such a key does not merely share it, it takes it.

Fork Agent SHALL therefore take ⌥⌘F rather than the reference's ⌘F, and ⌘F
SHALL stay free for a find.

Remove Agent SHALL have no key equivalent at all. The reference calls that
item Close Agent and gives it ⌘W, which belongs to Close Window here; the
losing item goes without rather than taking a second-choice key - the more
so as Remove Agent is the destructive one.

Restart with New Conversation has no counterpart in the reference, which
always starts a new conversation on restart. It SHALL take ⇧⌘R, Restart
Agent's key with Shift added, since it is that item's other half.

Every other item in the menu SHALL have none: the reference gives them
none either.

A shortcut SHALL do exactly what the menu item does, which includes doing
nothing when the item is disabled - no agent selected, or one the item does
not apply to.

#### Scenario: Restarting the selected agent by keyboard

- **WHEN** an agent is selected in the focused workspace window and the
  user presses ⌘R
- **THEN** the same confirmation appears, and confirming restarts the same
  agent, as choosing Agents > Restart Agent

#### Scenario: A shortcut for an item that does not apply

- **WHEN** a shell companion is selected - Fork Agent is shown disabled for
  it - and the user presses ⌥⌘F
- **THEN** nothing happens, matching the disabled item

#### Scenario: The find key is left alone

- **WHEN** the user presses ⌘F anywhere in the application
- **THEN** no Agents menu item runs, and the key remains available to a
  find

#### Scenario: A shortcut with no agent selected

- **WHEN** no agent is selected, or no workspace window is focused, and the
  user presses ⌘D
- **THEN** nothing happens

#### Scenario: Remove Agent has no shortcut

- **WHEN** the user opens the Agents menu
- **THEN** Remove Agent shows no key equivalent, and ⌘W remains Close
  Window

#### Scenario: Starting over by keyboard

- **WHEN** a non-shell agent is selected in the focused workspace window and
  the user presses ⇧⌘R
- **THEN** the same confirmation appears, and confirming restarts the agent in
  a new conversation, as choosing Agents > Restart with New Conversation

### Requirement: The Edit menu operates the focused text field

The Edit menu's Undo, Redo, Cut, Copy and Paste items SHALL dispatch the
text actions of the focused text field, and SHALL be enabled exactly when a
text field is focused.

They SHALL NOT take their keys away from anything else. Where no text field
claims them - the terminal pane, which answers ⌘C with its own copy-selection
- the items are disabled, and the key reaches that handler as it did before.

#### Scenario: Copying from a text field

- **WHEN** the user selects text in a field in the settings window and
  chooses Edit > Copy
- **THEN** the selection is copied, exactly as ⌘C in that field does

#### Scenario: The Edit menu with no text field focused

- **WHEN** the user focuses a terminal pane and opens the Edit menu
- **THEN** all five items are disabled

#### Scenario: The terminal keeps its copy key

- **WHEN** the user selects terminal output and presses ⌘C
- **THEN** the selection is copied by the terminal pane, unaffected by the
  Edit menu's claim on that key

### Requirement: The Window menu opens Knot's two global windows

The Window menu SHALL carry an item that opens the Command Center and an item
that opens the workspace manager, each with a key equivalent:

| Item | Key |
| --- | --- |
| Window > Command Center | the Open Command Center shortcut (default ⌥⌘0) |
| Window > Workspaces | ⌘0 |

The Command Center's key equivalent is user-configurable (`keybindings`). The
item SHALL show the current binding, and SHALL update when the user changes
it, without a restart. Workspaces keeps the fixed ⌘0.

Both SHALL be enabled at all times, including when no window is open at all.
They are how a user gets back to a window, so an enablement rule that depends
on a window being focused would disable them exactly when they are needed.

Choosing either SHALL open that window, or activate it if it is already open,
per `window-lifecycle`. The workspace manager is likewise a single window.
Their key equivalents SHALL do exactly what the items do.

The Command Center had no menu item and no shortcut, reachable only from a
toolbar button in the workspace manager - which is unreachable itself once the
manager is behind something else.

#### Scenario: Opening the Command Center from the menu

- **WHEN** the user chooses Window > Command Center
- **THEN** the Command Center window opens, or comes to the front if it was
  already open

#### Scenario: Opening the Command Center by keyboard

- **WHEN** the user presses ⌥⌘0 with the default binding in effect
- **THEN** the same thing happens as choosing Window > Command Center

#### Scenario: The menu follows a rebinding

- **WHEN** the user rebinds Open Command Center to ⌃⌘K and opens the Window menu
- **THEN** Window > Command Center shows ⌃⌘K

#### Scenario: Getting back to the manager

- **WHEN** the workspace manager is open behind two workspace windows and the
  user presses ⌘0
- **THEN** the manager comes to the front and is focused

#### Scenario: Reachable with nothing focused

- **WHEN** every Knot window is closed and the user opens the Window menu
- **THEN** Command Center and Workspaces are both enabled

### Requirement: The Window menu's own items precede the window list

The Window menu SHALL list Knot's own items - Command Center, Workspaces,
Personas, Prompts, Bench, Minimize and Zoom - before the list of open windows
macOS appends to that menu, with a separator between Knot's items and that
list.

Command Center and Workspaces SHALL come first, as a group separated from
the rest. Personas, Prompts and Bench SHALL follow as a second group,
separated from what comes after. Minimize and Zoom come last. The first group
navigates between workspaces, the second opens the libraries, and the last
manipulates the focused window. None of them belong next to each other.

macOS appends and maintains the trailing list of open windows itself, so Knot's
items SHALL be declared in that order rather than positioned after the fact.
Without the separator, a workspace called "Zoom" is indistinguishable from the
Zoom command, and the menu's fixed items shift down every time a window opens.

#### Scenario: Order in the menu

- **WHEN** the user opens the Window menu
- **THEN** Command Center and Workspaces appear first, then a separator, then
  Personas, Prompts and Bench, then a separator, then the open workspace
  windows on their shortcuts and a separator when any is open, then Minimize
  and Zoom, then a separator, then the open windows

#### Scenario: The fixed items do not move

- **WHEN** the user opens three more workspace windows and opens the Window
  menu again
- **THEN** Command Center, Workspaces, Personas, Prompts, Bench, Minimize and
  Zoom are in the same positions, and the three new windows are listed below
  the last separator

### Requirement: Close Window, Minimize and Zoom act on the focused window

File > Close Window, Window > Minimize and Window > Zoom SHALL be enabled and
SHALL act on whichever Knot window is focused - a workspace window, the
workspace manager, Settings or any dialog - the same way that window's
stoplight buttons do. Their key equivalents (⌘W, ⌘M) SHALL do the same.

They SHALL be answered app-wide rather than by each window, so a window
cannot be opened that the items fail to act on.

#### Scenario: Closing a workspace window from the menu

- **WHEN** a workspace window is focused and the user chooses File > Close
  Window, or presses ⌘W
- **THEN** that window closes, as it would from its close button

#### Scenario: Minimize and Zoom answer

- **WHEN** a Knot window is focused and the user opens the Window menu
- **THEN** Minimize and Zoom are enabled, and choosing one minimizes or zooms
  that window

### Requirement: The Help menu carries a Report an Issue item

In addition to the standard mac-wide table, the Help menu SHALL carry a
"Report an Issue…" item that opens the bug report window per `bug-reporting`.

The item SHALL have no key equivalent: GitHub gives the action none, and the
platform gives none to hand it. It SHALL always be enabled - a report can be
filed from a window in any state, and this is one of the two ways the user can
ask for help.

#### Scenario: Report an Issue opens the bug report window

- **WHEN** the user chooses Help > Report an Issue…
- **THEN** the bug report window opens attached to the active window per
  `bug-reporting`, and the item has no key equivalent displayed

#### Scenario: The item is not a placeholder

- **WHEN** the user opens the Help menu
- **THEN** Report an Issue… is enabled and answers, as Knot Help does

### Requirement: Knot Help opens the app's help page

Help > Knot Help SHALL be enabled whatever window is focused, and choosing it
or pressing ⌘? SHALL open Knot's page in the user's default browser.

#### Scenario: Choosing Knot Help

- **WHEN** the user chooses Help > Knot Help
- **THEN** Knot's help page opens in the default browser

### Requirement: The View menu lists the navigation shortcuts

The View menu SHALL carry an item for each workspace navigation shortcut in
`keybindings`, in this order, above the Enter Full Screen item macOS adds:

| Item | Key |
| --- | --- |
| View > Dashboard | the Toggle Dashboard shortcut (default ⌥⌘O) |
| View > Pull Requests | the Toggle Pull Requests shortcut (default ⌥⌘P) |
| separator | |
| View > Focus Agent Input | the Focus agent input shortcut (default ⌘L) |
| View > Jump to Bottom | the Jump to bottom shortcut (default ⌃⌘↓) |
| separator | |
| View > Select Agent ▸ | submenu, see "The View menu's Select Agent submenu" |
| separator | |

Choosing an item SHALL do exactly what its shortcut does (`keybindings`). Each
item SHALL show the shortcut's current binding and SHALL update when the user
rebinds it, without a restart.

Open Command Center and Select Workspace SHALL NOT appear in the View menu;
both are the Window menu's, Select Workspace as one item per open workspace
window (see "The Window menu lists open workspace windows"). The View menu SHALL still carry exactly one Enter Full Screen item, per
"Standard menu items carry the platform's key equivalents".

This diverges from the Swift reference, whose View menu holds Toggle Git
Panel, Toggle Sidebar, Detach Workspace, Cycle Workspace and Next/Previous
Agent. The port has none of those as shortcuts, and lists the ones it has.

#### Scenario: The items and their keys

- **WHEN** the user opens the View menu with a workspace window focused and no
  shortcut customized
- **THEN** it lists Dashboard (⌥⌘O), Pull Requests (⌥⌘P), Focus Agent Input
  (⌘L), Jump to Bottom (⌃⌘↓), Select Agent and Select Workspace, in that order,
  followed by a separator and then one Enter Full Screen item

#### Scenario: An item does what its shortcut does

- **WHEN** the agent view is showing and the user chooses View > Pull Requests
- **THEN** the Pull Requests panel is shown, the same as pressing ⌥⌘P

#### Scenario: The menu follows a rebinding

- **WHEN** the user rebinds Focus agent input to ⌃⌘I and opens the View menu
- **THEN** View > Focus Agent Input shows ⌃⌘I

### Requirement: View menu enablement follows the focused window

The Dashboard, Pull Requests, Focus Agent Input, Jump to Bottom and Select
Agent items SHALL be enabled only while a workspace window is focused, because
their shortcuts act only on that window. Beyond that:

- Focus Agent Input SHALL be disabled when the window has no agent selected.
- Jump to Bottom SHALL be disabled when the window has no agent selected, when
  the selected agent is in terminal mode, and while a Dashboard or Pull
  Requests panel is showing - the cases in which its shortcut does nothing.

Select Workspace SHALL be enabled whenever at least one workspace exists,
including with no Knot window open, because its shortcut works from anywhere.

A disabled item SHALL still show its key equivalent.

#### Scenario: No workspace window focused

- **WHEN** the Command Center is focused and the user opens the View menu
- **THEN** Dashboard, Pull Requests, Focus Agent Input, Jump to Bottom and
  Select Agent are disabled, and Select Workspace is enabled

#### Scenario: Jump to Bottom for a terminal agent

- **WHEN** a terminal-mode agent is selected and the user opens the View menu
- **THEN** Jump to Bottom is disabled and Focus Agent Input is enabled

#### Scenario: Jump to Bottom with a panel showing

- **WHEN** a panel-mode agent is selected, the Dashboard is showing, and the
  user opens the View menu
- **THEN** Jump to Bottom is disabled

### Requirement: The View menu's panel items show which panel is showing

View > Dashboard SHALL be checked while the focused workspace window shows the
Dashboard, and View > Pull Requests SHALL be checked while it shows the Pull
Requests panel. Neither SHALL be checked while the agent view is showing or
when no workspace window is focused.

#### Scenario: The Dashboard is showing

- **WHEN** the Dashboard is showing and the user opens the View menu
- **THEN** Dashboard is checked and Pull Requests is not

#### Scenario: Back to the agent view

- **WHEN** the user presses ⌥⌘O twice and opens the View menu
- **THEN** neither Dashboard nor Pull Requests is checked

### Requirement: The View menu's Select Agent submenu

View > Select Agent SHALL list the first nine agents in the focused workspace
window's sidebar, top to bottom, each by name. The Nth item SHALL show the
Select agent N shortcut (default ⌘N) and choosing it SHALL do what that
shortcut does. The selected agent's item SHALL be checked.

The submenu SHALL reflect the sidebar's current agents, names and order each
time it is opened, including agents added, removed, renamed or reordered since
launch. With no workspace window focused, or an empty workspace, the submenu
SHALL be disabled.

#### Scenario: Selecting an agent from the menu

- **WHEN** a workspace window lists agents X, Y and Z and the user chooses
  View > Select Agent > Y
- **THEN** Y is selected and shown, the same as pressing ⌘2, and Y's item
  shows ⌘2

#### Scenario: An agent added since the bar was built

- **WHEN** the user adds agent W to the focused workspace and opens View >
  Select Agent
- **THEN** W is listed in its sidebar position

#### Scenario: More than nine agents

- **WHEN** the focused workspace has twelve agents
- **THEN** View > Select Agent lists the first nine

### Requirement: The Window menu lists open workspace windows

The Window menu SHALL list, between Command Center and Workspaces and
Minimize and Zoom, one item for each of the first nine workspaces - in the
order the workspace manager lists them - whose window is open, each by name.
A workspace's item SHALL show its Select workspace N shortcut (default ⌥⌘N),
where N is its position in the manager's order, and choosing it SHALL do what
that shortcut does. The item for the focused workspace window's workspace
SHALL be checked. A workspace with no open window SHALL have no item: Select
workspace N does nothing for it, and an item macOS would enable regardless is
not offered.

The list SHALL reflect the open windows and the current workspace names and
order, including windows opened or closed and workspaces renamed or reordered
since launch. With no workspace window open, the list and its separator SHALL
be absent.

#### Scenario: Raising a workspace from the menu

- **WHEN** workspaces A, B and C are listed in that order, A's and C's windows
  are open, and the user opens the Window menu
- **THEN** it lists A with ⌥⌘1 and C with ⌥⌘3, and no item for B
- **WHEN** the user chooses C
- **THEN** C's window comes to the front, the same as pressing ⌥⌘3

#### Scenario: A renamed workspace

- **WHEN** workspace C's window is open and the user renames C to Backend
- **THEN** the Window menu's item reads Backend

### Requirement: File > New Agent opens the agent editor

The File menu SHALL carry a New Agent… item, directly below New Workspace, with
the fixed key equivalent ⌘T, the key the Swift reference uses for it. Choosing
the item or pressing ⌘T SHALL open the agent editor for a new agent in the
focused workspace window, the same dialog the sidebar's New agent control
opens. It SHALL work while a Dashboard or Pull Requests panel is showing.

The item SHALL be enabled only while a workspace window is focused, and ⌘T
SHALL do nothing in any other window. ⌘T is a fixed shortcut, so a navigation
shortcut customized to ⌘T SHALL be rejected like any other conflict with a
fixed shortcut (`keybindings`).

#### Scenario: New agent by keyboard

- **WHEN** a workspace window is focused and the user presses ⌘T
- **THEN** the agent editor opens for a new agent in that workspace

#### Scenario: From a panel

- **WHEN** the Pull Requests panel is showing and the user chooses File > New
  Agent…
- **THEN** the agent editor opens for a new agent in that workspace

#### Scenario: No workspace window focused

- **WHEN** the workspace manager is focused and the user opens the File menu
- **THEN** New Agent… is disabled and shows ⌘T

#### Scenario: Customizing onto ⌘T

- **WHEN** the user records ⌘T for Focus agent input
- **THEN** the recording is rejected as a conflict with New Agent

### Requirement: View > Artifacts

The View menu SHALL list an **Artifacts** item directly after Jump to Bottom and
before the separator above Select Agent. It dispatches the Toggle Artifacts
shortcut's action, and its key equivalent is that shortcut's binding, default
⌥⌘A. Its enablement comes from the owning workspace window registering the
action's handler, as the other navigation items' does. It is enabled only while
the selected agent has an artifact panel shown, or one closed that can be
reopened. It is checked while the panel is shown.

#### Scenario: The item is disabled without an artifact

- **WHEN** the owning window's selected agent has never had an artifact
- **THEN** View > Artifacts is disabled

#### Scenario: The item carries the shortcut

- **WHEN** the View menu is built with the default shortcuts
- **THEN** Artifacts shows ⌥⌘A beside its label

### Requirement: The Window menu opens the library windows

The Window menu SHALL carry Personas, Prompts and Bench items that open the
library windows (see `library-windows`). Each SHALL show its configurable
shortcut from `keybindings` as its key equivalent, following a customization.

Like Command Center and Workspaces, they SHALL be enabled at all times,
including when no window is open at all. Choosing one SHALL open its window,
or bring it to the front if it is already open, per `window-lifecycle`.

#### Scenario: Opening the Bench from the menu

- **WHEN** the user chooses Window > Bench
- **THEN** the Bench window opens, or comes to the front if it was already
  open

#### Scenario: Reachable with nothing focused

- **WHEN** every Knot window is closed and the user opens the Window menu
- **THEN** Personas, Prompts and Bench are all enabled

#### Scenario: The item shows its shortcut

- **WHEN** the user has not customized Open Bench and opens the menu
- **THEN** the Bench item shows ⌥⌘B

### Requirement: Edit > Find File…

The Edit menu SHALL carry Find File…, bound to ⌘⇧F as in the Swift reference,
after its text-editing items. It SHALL open `file-finder` for the selected
agent of the focused workspace window, and SHALL be disabled when no workspace
window is focused or it has no selected agent.

#### Scenario: Find File… with no agent selected

- **WHEN** the focused workspace window has no selected agent
- **THEN** Edit > Find File… is disabled

### Requirement: Windows and Linux open the menus from the title bar

gpui draws the system menu bar only on macOS. On every other platform, the
workspace window's and the workspace manager's title bars SHALL carry a menu
button whose dropdown opens the application menus as submenus, built from
the same definitions as the macOS bar, in the same order. It SHALL hold every
action the macOS bar holds except Hide Knot, Hide Others, Show All and the
Services menu, which act on AppKit's application-level visibility and have no
counterpart there. A rebuild of the menu bar SHALL reach the dropdown, so its
submenus never show an earlier snapshot.

#### Scenario: Settings and the library windows on Windows

- **WHEN** the user opens the title bar's menu button on Windows or Linux
- **THEN** Knot > Settings…, Personas, Prompts and Bench, and Help > Report an
  Issue… are there and open their windows

#### Scenario: An item the window can't handle is disabled

- **WHEN** the user opens the menu button in the workspace manager on Windows or
  Linux
- **THEN** File > New Agent… and Edit > Find File… are drawn disabled, as the
  macOS bar draws them with no workspace window focused, because nothing there
  handles them
- **AND** in a workspace window with an agent selected, both are enabled

An item SHALL be drawn disabled when its action has no handler on the
dispatch path from where the button dispatches it, nor an app-wide one: the
question macOS asks before drawing a menu item enabled.

#### Scenario: F10 opens the menus

- **WHEN** the user presses F10 in a workspace window or the workspace manager
  on Windows or Linux, wherever focus is in it, except a focused terminal pane
- **THEN** the menu button's dropdown opens, with the arrow keys moving through
  it, and F10 again closes it

#### Scenario: F10 in a focused terminal pane

- **WHEN** the user presses F10 while a terminal pane has focus
- **THEN** the terminal passes the key to its program, as htop and mc expect,
  and the menu does not open

F10 SHALL be a fixed binding off macOS only. A lone Alt, the other
convention, needs a modifier-only binding, which gpui does not have.

#### Scenario: No menu button on macOS

- **WHEN** Knot runs on macOS
- **THEN** no title bar carries the menu button, because the system bar shows
  the menus
