---
id: ADR-0011
title: Carry the gpui forks onto gpui-kit 0.12
status: superseded
superseded_by: ADR-0012
date: 2026-12-03
tags: [ui, dependencies, gpui-kit]
supersedes: [ADR-0003, ADR-0004, ADR-0006]
---

# ADR-0011: Carry the gpui forks onto gpui-kit 0.12

## Context

Knot moves to gpui-kit 0.12.0 (#548), which pins `gpui-pre` 0.3.15. Both forks
(ADR-0003, 0004, 0006, 0009) were cut from older releases.

0.12 still bounds `auto_grow` and `rows` to `TextareaMode`, and still has the
Shift+Enter submit-chord defects. It adds `TextView::link_tooltip`. Its wrap
table layout sizes columns from measured text but only shrinks the widest
ones, with no min-content floor.

## Decision

- `gpui-base`: branch `knot/table-columns-0.12.0` from `v0.12.0`, these commits:
  the two multi-line input commits, the two submit-chord fixes, and the new
  table commits that gives each wrap-layout column a `flex-basis` of its
  min-content width and grows it by `max - min`.
- Added for #644: branch `knot/link-click-slop-0.12.0`, the branch above plus
  three commits. A press selects text only once the pointer, or the text under
  it, has moved more than 3px, so a click that moves slightly still opens a
  link. 0.13.0 does not have this either. A link's tooltip is also rebuilt
  when the hovered link changes, so its gap fits that link's text.
- Drop the two link-hover commits. Knot draws the URL through
  `TextView::link_tooltip`. The link's Markdown title is no longer shown, since
  the builder receives only the URL. gpui-kit
  also hides the label after keyboard input until the pointer is used again,
  which #326's plugin did not.
- `gpui-pre` and `gpui-pre-macos`: branch `knot/menu-alternates-0.3.15`, the
  published 0.3.15 sources plus the menu alternates commit ported to `objc2`.

## Options considered

- **Use upstream's table layout.** It can squeeze a column below its widest
  word while the column beside it has room, which the `acp-panel-ui` contract
  forbids, and it overflows a very narrow frame.
- **Cherry-pick the 0.7 table commits.** Upstream rewrote the code they change.

## Consequences

- Upstream's test that a short multi-word column stays on one line now holds
  only for its scroll layout in the fork.
- gpui 0.3.15 wraps with ICU line breaking, which allows a break after a
  hyphen. The fork measures min-content with the same ICU segmenter, except
  that it keeps hyphenated words and "C++" whole, so their column stays wide
  enough for them.
- Exit condition: an upstream release with the relaxed input bound, the
  submit-chord fixes, a min-content table floor and a click tolerance on links.
- Keep the 0.7 branches: older commits resolve them.
