# Spec Delta

## ADDED Requirements

### Requirement: The application menu carries Check for Updates…

On macOS the application menu SHALL carry a "Check for Updates…" item directly after About Knot, as
the Swift reference placed it. It SHALL have no key equivalent: neither the platform nor the Swift
reference gives it one. Choosing it SHALL run an on-demand check per `app-updates`, and it SHALL be
disabled while a check, download or install is in progress.

#### Scenario: Placement

- **WHEN** the user opens the Knot menu on macOS
- **THEN** Check for Updates… is the item directly after About Knot, with no key equivalent shown

#### Scenario: Disabled during a check

- **GIVEN** a check for updates is in progress
- **WHEN** the user opens the Knot menu
- **THEN** Check for Updates… is disabled
