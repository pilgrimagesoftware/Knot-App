# Tasks

## 1. State

- [x] 1.1 `PanelState` keeps pins by message index, most recent first; only
      prompts and responses pin; pinning twice is a no-op
- [x] 1.2 What the strip shows: author, time and first line per pin

## 2. View

- [x] 2.1 Pin/unpin control in a prompt's and a response's hover controls
- [x] 2.2 The strip above the conversation: three rows, "+N more" expands,
      unpin per row
- [x] 2.3 Clicking a row scrolls to the message, stops following and
      highlights it briefly
- [x] 2.4 Catalogue keys for every new string

## 3. Docs

- [x] 3.1 `docs/site/latest/agents.md`: pinning messages

## 4. Tests

- [x] 4.1 State: pin, unpin, re-pin order, unpinnable kinds, first line
- [x] 4.2 Window: clicking a pin scrolls to the message and stops following;
      unpinning removes the strip
