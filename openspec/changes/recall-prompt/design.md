# Design

## D1. Give back what the user wrote, not the prompt as sent

The prompt as sent is the composer's text plus an `Attached: <path>` line per
attachment and the output of every `!` command run since the last prompt.
Recovering the user's text from that string means parsing a format whose parts
the user can also type. So the composer's text and attachment paths are kept as
a `PromptDraft` beside the prompt when it is sent, and that is what Recall
returns. The attachments go back into the pending-context table before the text
is set, because the text already holds each file's `@name` reference and the
buffer decides which rows survive.

`!` command output is not given back. The agent already has it, and pasting it
into the composer would present it as something the user typed.

## D2. Which prompt is "most recent"

A prompt still in the queue was sent after the running turn's prompt, so a
queued prompt the user wrote is recalled before the running one. Within the
queue, the newest is taken. An entry already being steered into the turn is on
its way to the agent and is skipped.

For the running turn, only the prompt that started it, and only while it is
still the latest prompt in the conversation. Once a prompt has been steered in,
the turn answers both, and stopping it to recall the first would discard the
second without telling the user.

## D3. Only prompts the user wrote

A prompt carries a draft only when it came from the user: the composer, or a
prompt sent on the user's behalf (`PromptOrigin::User`, such as a broadcast or a
saved prompt). Inbox nudges, startup prompts and Autopilot replies carry none and
cannot be recalled. Recalling one would put text the user never wrote into
their composer.

## D4. Recall stops through Stop's own path

Recall calls the same `stop_panel_prompt` as the stop control, so the Stop
button shows the same "stopping" state and a second press of either does not
send a second `session/cancel`. The prompt is marked before the stop is sent, so
a second Recall finds nothing to recall.

## D5. The key

⌥⌘Z, "undo send", beside the Edit menu's Undo and Redo. ⌥⌘R was rejected
because it is one key from Restart Agent (⌘R). ⌥⌘Z is free in Knot, in gpui-kit's
text input and in the terminal. It is fixed, like Collapse All Tool Calls, and
bound per platform because `KeyBinding::new` does not resolve `secondary-`.

## D6. Not persisted

The Recalled mark is a message index held for the session, like a pin. A
restored session replays the prompt without the mark.
