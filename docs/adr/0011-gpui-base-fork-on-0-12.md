---
id: ADR-0011
title: Carry the gpui forks onto gpui-kit 0.12
status: accepted
date: 2026-12-03
tags: [ui, dependencies, gpui-kit]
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

- `gpui-base`: branch `knot/table-columns-0.12.0` from `v0.12.0`, five commits:
  the two multi-line input commits, the two submit-chord fixes, and one new
  table commit that gives each wrap-layout column a `flex-basis` of its
  min-content width and grows it by `max - min`.
- Drop the two link-hover commits. Knot draws the URL through
  `TextView::link_tooltip`. The link's Markdown title is no longer shown, since
  the builder receives only the URL.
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
  hyphen. The fork still measures a hyphenated word as one piece, so its column
  stays wide enough for it.
- Exit condition: an upstream release with the relaxed input bound, the
  submit-chord fixes and a min-content table floor.
- Keep the 0.7 branches: older commits resolve them.
