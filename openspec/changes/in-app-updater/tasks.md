# Tasks

## 0. Maintainer prerequisites (not agent work)

0.1 blocks merging the client's public keys (2.3). 0.2-0.3 block merging the workflow changes (2.4-2.5, 2.7-2.9) only; client code may merge earlier (design D12 rollout). Item paths below are proposals; any name works if the workflows use the same one.

- [ ] 0.1 Maintainer generates the primary and backup minisign keypairs offline (`minisign -G`), stores both secret keys offline, and hands over the two public keys; verify by checking a test file signed with each key against its public key using `minisign -V`
- [ ] 0.2 GitHub settings on `pilgrimagesoftware/Knot-App`: (a) environment `release`, deployment policy = custom: branches `develop`, `main`, tag `v*`; no required reviewer; no environment secrets. (b) ruleset "release tags" on `refs/tags/v*`, enforcement active, rules: restrict creations, restrict updates, restrict deletions; bypass = the PSW CI GitHub App and the maintainer. Verify: `gh api repos/pilgrimagesoftware/Knot-App/environments/release/deployment-branch-policies --jq '.branch_policies[]|{name,type}'` lists exactly those three; `gh api repos/pilgrimagesoftware/Knot-App/rulesets` shows the tag ruleset; pushing a `v0.0.0-ruleset-test` tag with a personal token that isn't a bypass actor is refused
- [ ] 0.3 Akeyless (done by the maintainer from their own workstation, mirroring the sweetrpg pilot):
  - Items (static secrets): `/pilgrimagesoftware/ci/github-app` with key `private_key` (the PSW CI app's PEM); `/pilgrimagesoftware/knot/updater-signing` with keys `secret_key` (the primary minisign secret key file content) and `password`
  - Auth method: OAuth2/JWT for GitHub Actions OIDC, JWKS URL `https://token.actions.githubusercontent.com/.well-known/jwks`, issuer `https://token.actions.githubusercontent.com`, unique identifier `repository`, same audience settings as the sweetrpg pilot's method
  - Role `psw-ci-app`: read on `/pilgrimagesoftware/ci/github-app` only; associated with the auth method with sub-claims `repository_owner=pilgrimagesoftware`, `environment=release`
  - Role `knot-updater-signing`: read on `/pilgrimagesoftware/knot/updater-signing` only; associated with sub-claims `repository=pilgrimagesoftware/Knot-App`, `environment=release`, `ref_type=tag`
  - Org Actions variable `AKEYLESS_ACCESS_ID` on `pilgrimagesoftware` = the auth method's access ID, visible to Knot-App (and `github-actions` if it ever needs it)
  - Verify: from a scratch `workflow_dispatch` on a `v*` tag ref in environment `release`, both items fetch; from `develop` the CI app item fetches and the signing item is denied
  - When done, tell Knot Master: the two item paths and key names, the variable name, the verification run URL, and the date. Knot Master then unblocks 2.4-2.5 and 2.7-2.9

## 1. `knot-update` crate: feed, verification, versions

- [ ] 1.1 Create `crates/knot-update` (workspace member, `consts.rs`, `error.rs` with `UpdateError` + `Result`, lib-only `mod` layout), add `minisign-verify` and `semver` to `[workspace.dependencies]`; verify `make build` and `make declared-check` pass
- [ ] 1.2 Manifest types and parser (schema 1, unknown fields ignored, newer schema → `UnsupportedSchema`, 64 KiB cap, platform key for the running target, cumulative `security.advisories[{id, fixed_in}]` with GHSA-pattern IDs, `notes_url` repo-prefix check); verify unit tests for each case (bad advisory ID ignored, foreign `notes_url` replaced) plus a proptest that the parser never panics on arbitrary bytes
- [ ] 1.3 Signature verification against the built-in key IDs (Ed25519 only, prehashed only: `allow_legacy = false`); verify tests with fixture manifests signed by a test key: valid passes, one flipped byte → `BadSignature`, other key → `UnknownKey`, legacy signature → `BadSignature`. Test keys live under `tests/fixtures` and are never the release keys
- [ ] 1.4 Version decision with `semver` (strictly newer only, prerelease ordering) and security classification (running < any `fixed_in`); verify tests for equal, older, 1.47.0-rc.1 → 1.47.0, a replayed old manifest, and running 1.45 offered 1.48.0 with an advisory fixed in 1.47.1 → security update
- [ ] 1.5 Feed fetch with `ureq` (HTTPS on every redirect hop, at most 5 redirects, timeouts, `User-Agent: Knot/<version>`, size cap enforced while reading with `take(cap + 1)`) behind a small trait so tests use a local server or a fake; 404 → "no update information published", not an error; `pub_date` older than `FEED_STALE_AFTER` (60 days) logs a warning; verify tests for 404, oversize body (never buffered whole), an HTTP redirect hop refused, too many redirects, stale `pub_date`, and success
- [ ] 1.6 Streamed download with size enforcement and SHA-256 check that deletes the file on mismatch; verify tests for exact match, truncated, oversize, and a wrong digest leaving no file behind

## 2. Release pipeline publishes the signed feed

- [ ] 2.1 `make-feed` bin in `knot-update`: builds `latest.json` from a version, notes URL, the previous manifest (verified before use; its advisories carried forward), new advisories, and artifact files (digests computed from the files); verify a round-trip test that its output parses with 1.2, the digests match, and prior advisories survive
- [ ] 2.2 `package.yml`: build and upload `Knot_<ver>_aarch64.app.tar.gz` and add it to `SHA256SUMS`; never enable `update-test-override`, and fail if `strings` finds the override variable's name in the packaged binary; verify with a develop-push run artifact that holds the archive, `tar -tzf` shows only `Knot.app/` at the top level, and the strings check ran
- [ ] 2.3 Put the real public keys from 0.1 into `crates/knot-update/src/consts.rs`; verify a test that both parse as minisign Ed25519 public keys
- [ ] 2.4 `release.yml` jobs `feed-manifest` (no environment), `feed-sign` (environment `release`, Akeyless signing item, pinned+checksummed minisign, key in `$RUNNER_TEMP` under `umask 077`, `minisign -V` self-check, `if: always()` key deletion, no fallback secret) and `feed-publish` (no environment) per design D9, after `package`, before `homebrew`; verify with `actionlint`, `make pins-check`, a check that `feed-sign` has no `cargo`/`make`/`run:` step beyond the documented ones, and a dry run on a throwaway `v*` tag in a fork or a `workflow_dispatch` dry-run input that skips the upload
- [ ] 2.5 `resign-feed.yml` (`workflow_dispatch`: advisory ID + `fixed_in`) re-signing the **current latest** manifest through 2.4's jobs, refusing any ref that isn't a `v*` tag; verify with `actionlint` and a dry run whose output manifest keeps the original digests and prior advisories and adds the new one
- [ ] 2.6 Document key custody (Akeyless, roles, claims), rotation (D4) including the "v99 outranks the rotation release, delete it" limit, the `release` environment and tag ruleset, re-sign dispatch on the tag ref, and the fallback-removal trigger in `CONTRIBUTING.md` - Releases; verify the documented commands match the workflow steps
- [ ] 2.7 PR to `pilgrimagesoftware/github-actions`: port sweetrpg/github-actions PR #22 into `rust-prepare-release.yaml`, `rust-tag-release.yaml`, `rust-release.yaml` (`environment: release`, `id-token: write`, pinned Akeyless step `a24ec175… # v1.3.2`, CI app item, `|| secrets.PSW_CI_PRIVATE_KEY` fallback; tag-release resolves the merged `release/*` PR for `github.sha` against `inputs.release-branch`); verify with `actionlint` and a test caller run
- [ ] 2.8 Knot-App: bump the three `rust-*` pins to 2.7's merged SHA, add `id-token: write` to `prepare-release.yml` and `tag-release.yml`, move `tag-release.yml` to `push` on `main`, give `release.yml`'s `homebrew` job the Akeyless pattern; verify `actionlint`, `make pins-check`, and the next release's runs show the Akeyless step succeeding in prepare, tag, release and homebrew
- [ ] 2.9 After the first release where 2.8's Akeyless steps all succeeded: stop passing `PSW_CI_PRIVATE_KEY` in Knot-App's `secrets:` blocks and remove the `homebrew` job's fallback; verify a later release still succeeds with no `PSW_CI_PRIVATE_KEY` reference left in `.github/workflows/` (`grep -r`)

## 3. App: checks, announcements, settings, menu

- [ ] 3.1 `crates/knot/src/app_updates.rs` global with the D10 state enum, scheduler (first-check delay, 24 h interval, constants in `consts/integrations.rs`), results through `repaint_poll_tick`; verify tests with a fake feed: check after the delay, failure retried next interval, no request while the setting is off
- [ ] 3.2 Persisted settings `auto_check_updates` (default true), `skipped_update_version`, `announced_update_version`; verify settings-persistence tests for defaults, round-trip, and a pre-existing store without the keys
- [ ] 3.3 Announce-once notification, skip logic, and security override (a security update is announced even when skipped); verify tests for every `app-updates` scenario under "announced once", "skip", and "security updates"
- [ ] 3.4 Knot > Check for Updates… after About Knot (macOS), disabled while busy; verify the app-menu tests for placement, no key equivalent, and disabled state
- [ ] 3.5 Settings General → Updates section (switch + Check Now) after Notifications; update the existing "four sections" test to five; verify the settings-ui tests
- [ ] 3.6 Update window: versions, notes link, security label + advisory IDs (only those whose `fixed_in` is newer than the running version), `pub_date` on on-demand results, Install / Remind Me Later / Skip This Version (no Skip for security), up-to-date and failure states, Homebrew command with copy control, release page button on Linux/Windows; all text through `l10n::t`; verify render tests per state and l10n-key tests
- [ ] 3.7 Homebrew detection (D7), command shown is a compile-time constant; verify tests with a temp prefix: Caskroom present + `/Applications` path → Homebrew, Caskroom absent → direct, Caskroom present but bundle elsewhere → direct
- [ ] 3.8 Log every check result, verification failure, and install outcome; verify log assertions in the 3.1 and 4.x tests

## 4. macOS install

- [ ] 4.1 Writability pre-check of the bundle's parent and the staging folder on the same volume; staging created with exclusive create, mode 0700, refusing an existing path or symlink; verify tests with a read-only temp parent → `NotWritable` and no download, and with a pre-existing staging dir and a planted symlink → refused
- [ ] 4.2 Safe tar.gz unpack into staging (reject absolute paths, `..`, and entries outside `Knot.app/`); verify tests with crafted archives for each rejection
- [ ] 4.3 Bundle checks: identifier, version, code-signature validity, Team ID match when the running bundle has one; verify tests on fixture bundles (ad-hoc signed in the test, tampered after signing, wrong identifier, wrong version, running bundle with a Team ID vs. ad-hoc new bundle → refused)
- [ ] 4.4 Install and Restart through the normal quit path (quit warning honoured; cancel leaves everything untouched); verify a test that cancelling the quit warning leaves staging and the bundle unchanged
- [ ] 4.5 `--finish-update <staging> --wait-pid <pid>` helper mode handled before the UI starts: accept only a canonical `<bundle parent>/.Knot.app.update-*` path owned by the user and not a symlink, re-run 4.3's checks right before renaming, wait (30 s cap), two renames with rollback, `open`, delete the previous bundle, write `update-result.json`; next launch reads and reports it; verify tests on temp bundles for success, failure of the second rename (rollback), the parent never exiting (timeout, no swap), a path outside the bundle parent, a symlinked staging dir, and a staged bundle altered after verification (all refused, nothing renamed)
- [ ] 4.6 Verify on a real install that an in-app update leaves no `com.apple.quarantine` attribute (`xattr -l`) and the new version launches without a Gatekeeper prompt; record the result in the PR
- [ ] 4.7 Docs: `docs/site/latest/install.md` and README gain "Updating" (in-app, Homebrew → `brew upgrade --cask knot-ai`, Linux/Windows → release page) and the ad-hoc TCC re-prompt caveat; verify the docs build and links resolve

## 5. End-to-end

- [ ] 5.1 Local end-to-end against a test feed signed with a test key (the `update-test-override` cargo feature, never enabled in packaged builds): an installed older build detects, downloads, verifies, installs, and restarts into the newer build; verify by recording the steps and the final `About` version in the PR
- [ ] 5.2 Run the full gate `make fmt-check size-check declared-check pins-check lint test` and wait for green CI on all three platforms

## Workflow follow-up

- The first release containing the updater is installed manually; its upgrade notes say later releases arrive in-app.
- Before any security advisory is published, the next release is checked end to end on a real install (design Migration Plan step 3).
- Archive the change after the release that ships it.
