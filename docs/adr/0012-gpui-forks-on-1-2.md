---
id: ADR-0012
title: Carry the gpui forks onto gpui-kit 1.2
status: accepted
date: 2026-12-29
tags: [ui, dependencies, gpui, gpui-kit]
supersedes: [ADR-0009, ADR-0011]
---

# ADR-0012: Carry the gpui forks onto gpui-kit 1.2

## Context

Knot moves from gpui-kit 0.12.0 to 1.2.0 (#695). 1.2 builds on the official
`gpui` 0.3.0, so the `gpui-pre` snapshots ADR-0009 forked are gone from the
build. Two forks were cut from the old versions: `gpui-base` (ADR-0011) and
the menu alternates (ADR-0009).

1.2.0 still limits `auto_grow` and `rows` to `TextareaMode`, still has no
min-content floor for table columns, still selects text on a click that moves
slightly, and `gpui` still has no alternate menu items. Two of our commits,
the submit-chord fixes, now break tests upstream added for the opposite
behaviour.

## Decision

Both forks stay, consumed through `[patch.crates-io]` and pinned by revision.

- `gpui-base`: branch `knot/fork-1.2.0` on `pilgrimagesoftware/gpui-kit`, cut
  from `v1.2.0`.
- `gpui` and `gpui_platform_macos`: branch `knot/menu-alternates-gpui-0.3.0`
  on `pilgrimagesoftware/gpui-pre`, cut from the unchanged crates.io sources
  of 0.3.0.

| Commit | Change | On 1.2 |
| --- | --- | --- |
| `dbdd7a27` | auto-grow and rows on any multi-line input | ported |
| `a72fa400` | a newline's indent follows the layout, not the mode | ported |
| `a9aef318` | Shift+Enter submits without a newline | dropped |
| `f603411e` | the submit chord is not passed on | dropped |
| `d514b587` | table columns start at their min-content width | ported |
| `5bd23aa2` | min-content is split at ICU break points | ported |
| `94a1833c` | "C++" stays whole | ported |
| `5ed55f33` | a click may move 3px | ported |
| `22824fa8` | that tolerance survives scrolls that move no text | ported |
| `2c82855f` | a link's tooltip is rebuilt per link | ported |
| `2dfe517` | native alternate menu items | ported |

The `gpui-base` branch also gains `ac136f38`, a test that presses anywhere in
a character.

The composer replaces the two dropped commits. `wire_panel_send_key` takes
the send chord in the capture phase, before the input sees it, so the chord
that sends cannot also type a newline (#565). The input is left with only the
Enter presses that are newlines, and `submit_on_enter` is no longer used.

## Options considered

- **Handle the send chord in Knot** (chosen). It needs nothing from the
  toolkit, and it reads the setting on each press, so there is no copy in the
  widget to keep in step (#429).
- **Port the submit-chord commits.** Each breaks an upstream test, so each
  would be a behaviour we maintain against upstream for good.
- **Drop the forks.** The composer would stop growing, table words would break
  mid-word (`acp-panel-ui` forbids it), and the Agents menu would lose its
  Shift variants.

## Consequences

- `cargo tree` must show one `gpui`, from the fork. Two would be two
  incompatible sets of types. gpui-terminal and Postillion pin the same
  gpui-kit, so all of them move together.
- 1.2 gives Enter in an alert dialog to the focused button, where 0.12 always
  confirmed. The focus starts on OK unless its variant says otherwise. Knot's
  destructive confirmations go through `controls::ConfirmDestructive`, which
  puts it on Cancel, so Enter now cancels them. The milder ones (clear source
  folder, revoke trust, remove a listed pull request or a library location)
  keep the kit's `confirm`, where Enter still confirms.
- `App::open_window` returns a task. `window_registry` keeps requests made
  while a window is opening, so a single-instance window still opens once.
- Deleting or force-pushing either branch breaks CI. Keep the 0.7 and 0.12
  branches too: older commits resolve them.

### Exit condition

- `gpui-base`: a gpui-kit release with the relaxed input bound, the
  layout-based indent, a min-content table floor, a click tolerance on links
  and a tooltip rebuilt per link. A release with some of them means re-cutting
  the fork with the rest.
- `gpui` and `gpui_platform_macos`: a `gpui` release with alternate menu
  items. ADR-0009 has the upstream pull request text. Then adapt
  `agent_menu::agent_menu_item` if the API differs, and archive the fork.
