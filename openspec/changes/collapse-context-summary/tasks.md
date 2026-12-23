# Tasks

## 1. Recognising the summary

- [x] 1.1 Classify a replayed chunk not tagged as the user's, opening with the
      continuation preamble, as `UserChunk::ContextSummary`, stripped of its
      framing. Verify with `harness/tests.rs`, covering the stripped summary,
      an unknown framing, a harness origin, a human origin, and a prompt that
      quotes the preamble.
- [x] 1.2 Fold it into `PanelMessage::ContextSummary`, which never joins a
      prompt. Verify with `tests/replay.rs`.

## 2. Collapsed by default

- [x] 2.1 Store opened summaries by message index, and toggle only a summary.
      Verify with `tests/replay.rs`.
- [x] 2.2 Render a one-line disclosure `Button` that opens to the text, by
      click and by Enter/Space. Verify with `panel_view/tests/context_summary.rs`
      in a real window, and check that the keys resolve in
      `tests/l10n_catalog/panel.rs`.

## 3. Find and copy (#663)

- [x] 3.1 Search context summaries, collapsed too, in the text they render.
      Verify with `panel_view/find/tests.rs`.
- [x] 3.2 Open a collapsed summary when its match becomes current, and scroll
      to the match once its Markdown has parsed, a summary over 4 KiB too.
      It stays open once the find moves on. Verify with
      `workspace_window/panel/find_bar/tests.rs` and `tests/replay.rs`.
- [x] 3.3 Draw the opened summary as selectable Markdown, with a copy control.
      Verify with `panel_view/tests/context_summary.rs` and
      `tests/l10n_catalog/panel.rs`.

## 4. Verification

- [ ] 4.1 Verify in the running app: resume a Claude agent whose conversation
      was compacted, and see one collapsed row where the summary bubble was.
- [ ] 4.2 Verify in the running app: ⌘F a word only the summary holds; it
      opens and scrolls to the word. Select part of it, and copy it whole.
