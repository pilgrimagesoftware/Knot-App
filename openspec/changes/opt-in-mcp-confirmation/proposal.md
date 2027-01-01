## Why

The confirmation gate on `create-agent` and `create-worktree` (`mcp-auth` D9)
refused calls after 120 s and raised no notification, so a user who was away
lost them.

## What Changes

- The gate is a setting, off by default. Off, the calls run at once.
- On, Knot sets no time limit and raises a desktop notification.
- The MCP server honours `notifications/cancelled`, so a client that gives up
  takes its request out of the queue.

## Capabilities

### Modified Capabilities

- `mcp-tools`: confirmation becomes opt-in.

## Impact

`knot-core` settings, `knot-mcp` server, `knot-mcp-tools` gate, `knot` MCP
settings pane and notifications. An upgraded install runs these calls unasked
until the user turns the setting on.
