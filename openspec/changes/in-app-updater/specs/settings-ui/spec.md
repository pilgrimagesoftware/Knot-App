# Spec Delta

## MODIFIED Requirements

### Requirement: Window scope

The settings window SHALL show a tab strip with seven tabs — General,
Coding, Autopilot, Voice, MCP, Appearance, Keyboard — in that order, with
General selected by default when the window opens. Every tab SHALL render
its real pane; none render a placeholder. Update controls SHALL appear only in
the General tab's Updates section.

Personas, Prompts and Bench are not tabs. Each has a window of its own (see
`library-windows`).

The Keyboard tab's contents are specified by `keybindings`. The Swift reference
has no Keyboard tab.

#### Scenario: General is the default tab

- **WHEN** the settings window opens
- **THEN** the General tab is selected and its five sections (Appearance,
  Startup, Notifications, Updates, Agent Panel) are visible

#### Scenario: Keyboard is the last tab

- **WHEN** the settings window opens
- **THEN** Keyboard is the seventh tab, after Appearance

#### Scenario: The libraries are not tabs

- **WHEN** the settings window opens
- **THEN** its tab strip has no Personas, Prompts or Bench tab

## ADDED Requirements

### Requirement: Updates section

The General tab SHALL show an "Updates" section after Notifications with an "Automatically check for
updates" switch, on by default, and a Check Now button that runs an on-demand check per `app-updates`.
The switch SHALL persist immediately on change and take effect without a restart. Check Now SHALL be
disabled while a check, download or install is in progress.

#### Scenario: Turning automatic checks off persists

- **WHEN** the user turns off "Automatically check for updates"
- **THEN** the setting is saved as off immediately and no further scheduled check runs in this session

#### Scenario: Default on

- **GIVEN** a settings store with no update setting
- **WHEN** the settings window opens
- **THEN** "Automatically check for updates" is on

#### Scenario: Check Now on every platform

- **WHEN** the user presses Check Now on macOS, Linux or Windows
- **THEN** an on-demand check runs and its result is shown
