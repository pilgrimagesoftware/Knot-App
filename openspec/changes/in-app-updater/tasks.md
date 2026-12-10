# Tasks

## 0. Maintainer prerequisites (not agent work; blocks merging group 2)

- [ ] 0.1 Maintainer generates the primary and backup minisign keypairs offline (`minisign -G`), stores both secret keys offline, and hands over the two public keys; verify by checking a test file signed with each key against its public key using `minisign -V`
- [ ] 0.2 Maintainer creates the GitHub environment `release` (deployment policy: `v*` tags only) with secrets `UPDATER_SIGNING_KEY` and `UPDATER_SIGNING_KEY_PASSWORD` (primary key only); verify that `gh api repos/pilgrimagesoftware/Knot-App/environments/release` shows the tag policy

## 1. `knot-update` crate: feed, verification, versions

- [ ] 1.1 Create `crates/knot-update` (workspace member, `consts.rs`, `error.rs` with `UpdateError` + `Result`, lib-only `mod` layout), add `minisign-verify` and `semver` to `[workspace.dependencies]`; verify `make build` and `make declared-check` pass
- [ ] 1.2 Manifest types and parser (schema 1, unknown fields ignored, newer schema → `UnsupportedSchema`, 64 KiB cap, platform key for the running target); verify unit tests for each case plus a proptest that the parser never panics on arbitrary bytes
- [ ] 1.3 Signature verification against the built-in key IDs (Ed25519 only); verify tests with fixture manifests signed by a test key: valid passes, one flipped byte → `BadSignature`, other key → `UnknownKey`. Test keys live under `tests/fixtures` and are never the release keys
- [ ] 1.4 Version decision with `semver` (strictly newer only, prerelease ordering); verify tests for equal, older, 1.47.0-rc.1 → 1.47.0, and a replayed old manifest
- [ ] 1.5 Feed fetch with `ureq` (HTTPS only, timeouts, `User-Agent: Knot/<version>`, size cap) behind a small trait so tests use a local server or a fake; verify tests for 404, oversize, and success
- [ ] 1.6 Streamed download with size enforcement and SHA-256 check that deletes the file on mismatch; verify tests for exact match, truncated, oversize, and a wrong digest leaving no file behind

## 2. Release pipeline publishes the signed feed

- [ ] 2.1 `make-feed` bin in `knot-update`: builds `latest.json` from a version, notes URL, optional advisories, and artifact files (digests computed from the files); verify a round-trip test that its output parses with 1.2 and the digests match
- [ ] 2.2 `package.yml`: build and upload `Knot_<ver>_aarch64.app.tar.gz` and add it to `SHA256SUMS`; verify with a develop-push run artifact that holds the archive and `tar -tzf` shows only `Knot.app/` at the top level
- [ ] 2.3 Put the real public keys from 0.1 into `crates/knot-update/src/consts.rs`; verify a test that both parse as minisign Ed25519 public keys
- [ ] 2.4 `release.yml` job `update-feed` (environment `release`, after `package`, before `homebrew`): generate, sign with `minisign -S -t "knot <version>"`, verify against the primary public key from `consts.rs`, upload both files, fail if the secret is missing; verify with `actionlint`, `make pins-check`, and a dry run on a throwaway tag in a fork or a `workflow_dispatch` dry-run input that skips the upload
- [ ] 2.5 `resign-feed.yml` (`workflow_dispatch`: tag, advisory IDs) reusing 2.1 and 2.4's signing step; verify with `actionlint` and a dry run whose output manifest flags security and keeps the original digests
- [ ] 2.6 Document key custody, rotation (D4), the `release` environment, and the re-sign procedure in `CONTRIBUTING.md` - Releases; verify the documented commands match the workflow steps

## 3. App: checks, announcements, settings, menu

- [ ] 3.1 `crates/knot/src/app_updates.rs` global with the D10 state enum, scheduler (first-check delay, 24 h interval, constants in `consts/integrations.rs`), results through `repaint_poll_tick`; verify tests with a fake feed: check after the delay, failure retried next interval, no request while the setting is off
- [ ] 3.2 Persisted settings `auto_check_updates` (default true), `skipped_update_version`, `announced_update_version`; verify settings-persistence tests for defaults, round-trip, and a pre-existing store without the keys
- [ ] 3.3 Announce-once notification, skip logic, and security override (a security update is announced even when skipped); verify tests for every `app-updates` scenario under "announced once", "skip", and "security updates"
- [ ] 3.4 Knot > Check for Updates… after About Knot (macOS), disabled while busy; verify the app-menu tests for placement, no key equivalent, and disabled state
- [ ] 3.5 Settings General → Updates section (switch + Check Now) after Notifications; update the existing "four sections" test to five; verify the settings-ui tests
- [ ] 3.6 Update window: versions, notes link, security label + advisory IDs, Install / Remind Me Later / Skip This Version (no Skip for security), up-to-date and failure states, Homebrew command with copy control, release page button on Linux/Windows; all text through `l10n::t`; verify render tests per state and l10n-key tests
- [ ] 3.7 Homebrew detection (D7); verify tests with a temp prefix: Caskroom present + `/Applications` path → Homebrew, Caskroom absent → direct, Caskroom present but bundle elsewhere → direct
- [ ] 3.8 Log every check result, verification failure, and install outcome; verify log assertions in the 3.1 and 4.x tests

## 4. macOS install

- [ ] 4.1 Writability pre-check of the bundle's parent and the staging folder on the same volume; verify tests with a read-only temp parent → `NotWritable` and no download
- [ ] 4.2 Safe tar.gz unpack into staging (reject absolute paths, `..`, and entries outside `Knot.app/`); verify tests with crafted archives for each rejection
- [ ] 4.3 Bundle checks: identifier, version, code-signature validity, Team ID match when the running bundle has one; verify tests on fixture bundles (ad-hoc signed in the test, tampered after signing, wrong identifier, wrong version)
- [ ] 4.4 Install and Restart through the normal quit path (quit warning honoured; cancel leaves everything untouched); verify a test that cancelling the quit warning leaves staging and the bundle unchanged
- [ ] 4.5 `--finish-update <staging> --wait-pid <pid>` helper mode handled before the UI starts: wait (30 s cap), two renames with rollback, `open`, delete the previous bundle, write `update-result.json`; next launch reads and reports it; verify tests on temp bundles for success, failure of the second rename (rollback), and the parent never exiting (timeout, no swap)
- [ ] 4.6 Verify on a real install that an in-app update leaves no `com.apple.quarantine` attribute (`xattr -l`) and the new version launches without a Gatekeeper prompt; record the result in the PR
- [ ] 4.7 Docs: `docs/site/latest/install.md` and README gain "Updating" (in-app, Homebrew → `brew upgrade --cask knot-ai`, Linux/Windows → release page) and the ad-hoc TCC re-prompt caveat; verify the docs build and links resolve

## 5. End-to-end

- [ ] 5.1 Local end-to-end against a test feed signed with a test key (a debug-only feed override, compiled out of release builds): an installed older build detects, downloads, verifies, installs, and restarts into the newer build; verify by recording the steps and the final `About` version in the PR
- [ ] 5.2 Run the full gate `make fmt-check size-check declared-check pins-check lint test` and wait for green CI on all three platforms

## Workflow follow-up

- The first release containing the updater is installed manually; its upgrade notes say later releases arrive in-app.
- Before any security advisory is published, the next release is checked end to end on a real install (design Migration Plan step 3).
- Archive the change after the release that ships it.
