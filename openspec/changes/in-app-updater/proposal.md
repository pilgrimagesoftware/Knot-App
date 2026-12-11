# Proposal

## Why

Knot has no update path (#9). The Swift app updated through Sparkle; the Rust port ships a DMG, a
Homebrew cask and two plain archives, and nothing in the app tells a user a newer release exists.
That blocks publishing the drafted security advisories: an advisory is only useful once users can
get the fix, so the updater has to work before any of them is published.

## What Changes

- Knot checks a release feed for a newer version shortly after launch and once a day, and on demand
  from a new **Check for Updates…** menu item. A setting turns the automatic checks off.
- The feed is a manifest published with each release and signed with an ed25519 key. Knot accepts
  only a manifest whose signature verifies against a public key built into the binary, and only an
  artifact whose SHA-256 matches the signed manifest. It refuses an update to a version that isn't newer
  than the running one.
- The manifest carries every published security advisory with the first version that fixes it. When
  the running version predates a fix, Knot labels the offer a **security update** in the update window
  and the notification, and a skipped version doesn't hide it.
- On macOS, Knot downloads, verifies and installs the update itself, then restarts into it after the
  user confirms. It never installs without the user's confirmation.
- When Knot was installed with the Homebrew cask, it still checks and announces updates, but in
  place of installing it shows `brew upgrade --cask knot-ai`, so it never fights Homebrew's records
  (issue comment, 2026-11-26).
- On Linux and Windows, Knot checks and announces, and its install action opens the release page.
- The release workflow publishes the signed manifest and a macOS app archive with every release, and
  fails the release if it can't sign.
- The Settings window gains an Updates section in General. Settings and About lose the
  "no update control" wording, which only held "until the port can actually update itself".

### Behavior carried over from Sparkle, and behavior dropped

Read from the Swift tree as it stood before its removal (`d0a84963^`): `Skwad/Updater/UpdaterManager.swift`,
`Skwad/SkwadApp.swift:380-382`, `Skwad/Views/Settings/GeneralSettingsView.swift:49-56`, and
`Skwad/Info.plist` (`SUFeedURL` = a GitHub `releases/latest/download/appcast.xml`, `SUPublicEDKey` =
an EdDSA key). The Swift code configures Sparkle's standard controller and adds no behavior of its own.
Anything else Sparkle did came from its defaults.

- Carried over: a check on launch and on Sparkle's default daily schedule. **Check for Updates…**
  placed directly after About in the app menu and disabled while a check is running. An "Updates"
  section in General Settings with one "Automatically check for updates" toggle, default on. A feed
  hosted on the GitHub release's `latest/download` URL and signed with an ed25519 key. Sparkle's standard
  update window: release notes, Install, Remind Me Later, Skip This Version.
- Dropped, by decision: Sparkle's silent automatic install (`SUAutomaticallyUpdate`). Every install
  is confirmed. Delta updates. The appcast XML format (replaced by a JSON manifest). Installing on
  Linux and Windows (announce only).

### Non-goals

- Apple Developer ID signing and notarization (security finding M5b). It needs a maintainer decision
  and an Apple membership. This change works with today's ad-hoc signed builds and tightens itself when a
  Developer ID is present (design D6). It does not add one.
- Beta or prerelease channels. Downgrades and rollback to an earlier release.
- Updating ACP adapters (`adapter-updates` covers those).
- A Mac App Store, Linux package or Windows installer build.

## Capabilities

### New Capabilities

- `app-updates`: checking for, announcing, verifying and installing a new Knot release, including
  Homebrew-installed copies and security updates.
- `release-update-feed`: what each release publishes for the updater (signed manifest, macOS app
  archive) and the release workflow's obligations around the signing key.

### Modified Capabilities

- `app-menu`: adds a Check for Updates… item.
- `settings-ui`: `Window scope` drops "no check for updates control", and a new `Updates section`
  requirement gives General an automatic-check switch and a Check Now button.
- `about-ui`: `The window credits what the app is built from` keeps About free of update controls,
  but now as a design choice that points to `app-updates`, not a stopgap.

## Impact

- New crate `crates/knot-update` (feed fetch, manifest parse and verify, version comparison,
  Homebrew detection, staged install). The UI wiring goes in `crates/knot`: an `app_updates.rs`
  global modelled on `adapter_updates.rs`, the update window, the menu item, the Settings
  section, and l10n keys.
- New dependencies: `minisign-verify` (MIT, no dependencies) for signature checks and `semver` (no
  dependencies) for version ordering. HTTP uses the
  existing workspace `ureq`, and hashing uses the existing `sha2`.
- `.github/workflows/package.yml` and `release.yml`: build and upload `Knot_<ver>_aarch64.app.tar.gz`,
  generate `latest.json`, sign it in a job that runs no project code, and upload it. The signing key lives
  in Akeyless, fetched over GitHub OIDC only by tag runs in a `release` environment; a ruleset restricts
  `v*` tags. A Knot-only CI app (`knot-ci`), keyed only in Akeyless, replaces the shared PSW CI app for
  every Knot-App write, following the sweetrpg pilot (`pilgrimagesoftware/github-actions` `rust-*`
  workflows, tagging moves to `push` on `main`, Prepare Release is dispatched on `main`); psw-ci is
  removed from Knot-App.
- `packaging/homebrew/knot-ai.rb.in`: no change. The cask must not declare `auto_updates`.
- Docs: `docs/site/latest/install.md` and README (updating, Homebrew), `CONTRIBUTING.md` (key
  custody, rotation, what to do if a release can't be signed).
- An architecture decision record candidate (updater approach and key custody). The draft is kept
  outside the repo until the maintainer approves it.
