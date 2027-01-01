## ADDED Requirements

### Requirement: Reporting is opt-in

Knot SHALL send nothing to Sentry unless the user has turned **Send error
reports** on. The setting SHALL default to off, and turning it off SHALL stop
sending without a restart.

#### Scenario: Fresh install

- **WHEN** Knot runs and the user has not changed the setting
- **THEN** no request reaches Sentry, whatever fails

#### Scenario: No DSN

- **WHEN** a release build has no compiled-in DSN
- **THEN** the setting is not shown and nothing is sent, whatever `SENTRY_DSN`
  holds

#### Scenario: A user's own SENTRY_DSN

- **WHEN** a build has a compiled-in DSN and `SENTRY_DSN` is exported
- **THEN** reports go to the compiled-in DSN

### Requirement: Reports carry nothing the user or an agent wrote

A report SHALL NOT contain agent prompts, terminal output, file paths,
tokens, the host name or a user identity. Only Knot's own `tracing` events
SHALL be forwarded, and a panic's message SHALL be withheld.

#### Scenario: A panic quoting user text

- **WHEN** Knot panics with a message that quotes a string it was handling
- **THEN** the report carries the stack trace and not the message

### Requirement: Reports name the release and environment

Each report SHALL carry `knot@<version>` as its release and `development` or
`production` as its environment. Traces SHALL be sampled at 1.0 in a debug
build and 0.1 in a release build.

#### Scenario: A release build

- **WHEN** a release build with reporting on starts an agent
- **THEN** one in ten such traces is sent, marked `production`
