# Tasks

## 1. State

- [x] 1.1 `PromptDraft`: the composer's text and attachments, merged ahead of an
      existing draft with a blank line
- [x] 1.2 `PanelState`: the running turn's prompt is recallable once, only
      while it is the latest prompt; `recall` marks it and returns its draft
- [x] 1.3 Queue entries carry a draft; `take_recallable` takes the newest one
      the user wrote that is not being steered

## 2. Window

- [x] 2.1 The composer's send keeps the draft; other user-origin prompts keep
      their text; Knot's own prompts keep none
- [x] 2.2 Recall: queued first (no cancel), else stop the turn through Stop's
      path and fill the composer, caret at the end, chips restored
- [x] 2.3 Edit > Recall Prompt and ⌥⌘Z / Ctrl+Alt+Z, enabled only when there is
      something to recall

## 3. View

- [x] 3.1 The recall control on the running prompt
- [x] 3.2 A recalled prompt is muted and marked "Recalled"
- [x] 3.3 Catalogue keys for every new string

## 4. Docs

- [x] 4.1 `docs/site/latest/agents.md`: recalling a prompt
- [x] 4.2 `docs/site/latest/settings.md`: the Edit menu row

## 5. Tests

- [x] 5.1 State: running, finished, steered, Knot-sent, recalled twice, merge
- [x] 5.2 Queue: newest user prompt taken, steered and Knot-sent skipped
- [x] 5.3 Window: the control stops the turn and fills the composer with the
      draft kept and chips restored; the key recalls a queued prompt without
      stopping; nothing to recall after the turn; the composer's send round-trips
- [x] 5.4 The key is bound to the action
