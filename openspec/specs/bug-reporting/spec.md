# bug-reporting Specification

## Purpose

Defines what Knot supplies to the Report an Issue dialog. The dialog, scrubbing,
issue body and delivery are Postillion's, at the tag `crates/knot/Cargo.toml`
pins: see its [README](https://github.com/pilgrimagesoftware/Postillion/blob/v0.2.0/README.md).

## Requirements

### Requirement: The report dialog is opened from the Help menu

The Help menu SHALL carry a "Report an Issue…" item that opens the dialog on the
active window, and SHALL NOT stack a second dialog over one already open there.

#### Scenario: Choosing the item twice

- **WHEN** the user chooses Help > Report an Issue… with the dialog already open
- **THEN** there is still one dialog

### Requirement: Knot supplies its repository, kinds, logs and diagnostics

Knot SHALL file on its own repository, offer Bug (`bug`) and Feature request
(`enhancement`), offer the application and MCP server logs for a bug only, and
attach the app version, OS and architecture.

#### Scenario: A feature request

- **WHEN** the user chooses Feature request
- **THEN** the issue is labeled `enhancement` and no log is offered

### Requirement: The dialog's text comes from Knot's catalog

Every Postillion text key SHALL resolve in Knot's localization catalog.

#### Scenario: A missing key

- **WHEN** the catalog has no entry for a key
- **THEN** Knot answers nothing and Postillion shows its English default
