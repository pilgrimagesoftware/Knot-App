## Why

Crashes and failures in a packaged Knot leave a log on the user's machine and nothing else, so nobody hears about them unless the user files an issue.

## What Changes

- A new `knot-telemetry` crate sends errors, panics, traces and structured logs to Sentry.
- A **Send error reports** setting (General), off by default. Nothing is sent while it is off.
- Only Knot's own `tracing` events are forwarded, with fixed messages. Panic messages, host name and file paths are removed before sending. Existing `eprintln!` logging stays local.
- The DSN is `SENTRY_DSN` at build time; only a debug build without one reads it at run time. A build without one offers no setting.

## Capabilities

### New Capabilities

- `error-reporting`

### Modified Capabilities

## Impact

New dependencies `sentry`, `tracing`, `tracing-subscriber`. `package.yml` passes `SENTRY_DSN` to release builds.
