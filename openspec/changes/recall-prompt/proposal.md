# Proposal

## Why

A prompt sent with a typo, a missing detail or the wrong file attached can only
be fixed today by stopping the turn, scrolling up, copying the prompt, pasting
it back and editing it (#561). Recall does that in one action.

## What Changes

- **Recall** on the user's most recent prompt: a control on that prompt while
  its turn runs, **Edit > Recall Prompt**, and ⌥⌘Z (Ctrl+Shift+R off macOS).
- For a prompt whose turn is running, Recall stops the turn the same way Stop
  does (`session/cancel`), then puts what the user wrote back in the composer,
  with its attachments as chips again and the caret at the end.
- A draft already in the composer is kept: the recalled prompt goes first, then
  a blank line, then the draft.
- The prompt stays in the conversation, muted and marked **Recalled**, with any
  partial response. The agent has read it and ACP cannot take it back.
- A prompt that is queued and not yet sent is taken out of the queue and put
  back in the composer; nothing is cancelled.

### Non-goals

- Editing or retrying an older prompt, or one whose turn has finished. That is
  #520.
- Removing the prompt from the agent's context.
- Making the key configurable.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `acp-panel-ui`: adds "Recalling a prompt".
- `queued-message-management`: adds "Recalling a queued prompt".
- `app-menu`: adds "Edit > Recall Prompt".
- `keybindings`: adds "Recalling a prompt by shortcut".

## Impact

`knot`: `panel_state` (which prompt can be recalled, the Recalled mark),
`panel_view` (the control and the mark), `workspace_window` (stop, queue,
composer), the fixed key and the Edit menu. User docs: `agents.md`,
`settings.md`.
