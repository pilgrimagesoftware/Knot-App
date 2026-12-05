# bug-reporting Specification

## Purpose

Defines what Knot supplies to the Report an Issue dialog. The dialog, scrubbing,
issue body and delivery are Postillion's, at the tag `crates/knot/Cargo.toml`
pins: see its [README](https://github.com/pilgrimagesoftware/Postillion/blob/v0.3.0/README.md).

## Requirements

### Requirement: The report dialog is opened from the Help menu

The Help menu SHALL carry a "Report an Issue…" item that opens the report in its
own window, and SHALL NOT open a second one while it is open.

#### Scenario: Choosing the item twice

- **WHEN** the user chooses Help > Report an Issue… with the report window already open
- **THEN** there is still one report window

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

### Requirement: Knot credentials are scrubbed from reports

Knot SHALL supply a scrub rule matching every MCP credential it issues, so none
survives in a report's text or attached logs.

#### Scenario: A credential in an attached log

- **WHEN** an attached log holds a Knot MCP credential
- **THEN** the report carries `<knot-credential>` in its place
