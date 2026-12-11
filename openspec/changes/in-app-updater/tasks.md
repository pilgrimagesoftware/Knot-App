# Tasks

## 0. Maintainer prerequisites (not agent work)

0.1 blocks merging the client's public keys (2.3). 0.2-0.3 block merging the workflow changes (2.4-2.5, 2.7-2.9) only, except 0.2 (c)-(d), which follow 2.8 (see 2.9). The design assumes Knot-App stays public on the org's Free plan (D4); environment policies and rulesets aren't enforced on private repos there; client code may merge earlier (design D12 rollout). Akeyless names in 0.3 are the ones the maintainer created; workflows (2.4, 2.8) must use the same ones.

- [ ] 0.1 Maintainer generates the primary and backup minisign keypairs offline with minisign 2 (`minisign -G`, SLH-DSA), stores both secret keys offline, and hands over the two public keys; verify by checking a test file signed with each key against its public key using `minisign -V`
- [ ] 0.2 GitHub settings on `pilgrimagesoftware/Knot-App` (design D4, D12). Done already: the `main` ruleset requires 1 approving review with stale reviews dismissed (set 2026-12-10 23:29Z; verify `gh api repos/pilgrimagesoftware/Knot-App/rulesets/24759257 --jq '.rules[]|select(.type=="pull_request").parameters|{required_approving_review_count,dismiss_stale_reviews_on_push}'` prints `1` and `true`). To do:
  - (a) Environment `release`, deployment policy = custom: branch `main`, tag `v*`, nothing else (not `develop`); no required reviewer; no environment secrets
  - (b) Ruleset "release tags" on `refs/tags/v*`, enforcement active, rules: restrict creations, restrict updates, restrict deletions; bypass = the `knot-ci` app (0.3) and the maintainer, nobody else
  - (c) `develop` ruleset: bypass list = `knot-ci` (for the merge-back) and org admins; remove psw-ci (integration 4234816) in the same edit
  - (d) Repository access of the psw-ci app no longer includes Knot-App (org settings → GitHub Apps → psw-ci → Repository access). Do (c) and (d) only after 2.8 is merged into `develop` (2.9)
  - Release and hotfix PRs to `main` are opened by `knot-ci`, so the maintainer can approve them; Prepare Release leaves auto-merge on and the PR merges once approved. A PR to `main` opened from the maintainer's own account can't be approved by that account and merges only through the admin bypass
  - Verify: `gh api repos/pilgrimagesoftware/Knot-App/environments/release/deployment-branch-policies --jq '.branch_policies[]|{name,type}'` lists exactly `main` (branch) and `v*` (tag); `gh api repos/pilgrimagesoftware/Knot-App/rulesets` shows `develop`, `main` and the tag ruleset; `gh api repos/pilgrimagesoftware/Knot-App/rulesets/<id> --jq '.bypass_actors'` for the tag and `develop` rulesets names only `knot-ci` and the maintainer/org admins; `gh repo view pilgrimagesoftware/Knot-App --json visibility` is `PUBLIC`; pushing a `v0.0.0-ruleset-test` tag with a token that isn't a bypass actor is refused
- [ ] 0.3 New GitHub App and Akeyless (done by the maintainer from their own workstation, mirroring the sweetrpg pilot). Everything in Akeyless lives under `/pilgrimage/ci/knot`:

  | Akeyless object | Name | Purpose |
  |---|---|---|
  | Auth method (OAuth2/JWT) | `/pilgrimage/ci/knot/github-actions` | Lets a Knot-App workflow log in with its GitHub OIDC token |
  | Static secret | `/pilgrimage/ci/knot/app` | The `knot-ci` app's private key (PEM), key `private_key` |
  | Static secret | `/pilgrimage/ci/knot/updater-signing` | The primary minisign secret key, keys `secret_key` and `password` |
  | Role | `/pilgrimage/ci/knot/app` | Read on the `app` secret only |
  | Role | `/pilgrimage/ci/knot/updater-signing` | Read on the `updater-signing` secret only |

  Steps:
  1. GitHub: create app `knot-ci` owned by `pilgrimagesoftware`. Repository permissions: contents write, pull requests write, metadata read. No `workflows` permission (a merge-back that carries workflow changes is done by the maintainer), no webhook. Install it on `Knot-App` and `homebrew-tap` only.
  2. Generate the app's private key, paste it into the `app` secret, then delete the downloaded file. It never becomes a GitHub secret.
  3. Put the minisign secret key file content (from 0.1) and its password into the `updater-signing` secret.
  4. Auth method `github-actions`: JWKS URL `https://token.actions.githubusercontent.com/.well-known/jwks`, issuer `https://token.actions.githubusercontent.com`, unique identifier `repository`, audience as in the sweetrpg pilot's method.
  5. Associate the auth method with each role, with these sub-claims:
     - role `app`: `repository=pilgrimagesoftware/Knot-App`, `environment=release`
     - role `updater-signing`: the same two, plus `ref_type=tag` (signing only ever runs on a `v*` tag)
     Never bind on `repository_owner` alone: that would let any org repo match. Don't reuse psw-ci's Akeyless items or roles.
  6. GitHub variables: repository variable `KNOT_CI_APP_ID` on Knot-App = the app ID; org Actions variable `AKEYLESS_ACCESS_ID` = the auth method's access ID, visible to Knot-App. Neither is secret.
  7. Verify with a scratch `workflow_dispatch` workflow in environment `release`:
     - on a `v*` tag: both secrets fetch
     - on `main`: `app` fetches, `updater-signing` is denied
     - on `develop`: GitHub refuses to start the job (deployment policy from 0.2 (a))
     - from another org repo (for example a scratch branch of `pilgrimagesoftware/github-actions`): both are denied
  8. Tell Knot Master the app ID, the four verification run URLs and the date. Knot Master then unblocks 2.4-2.5 and 2.7-2.9.

## 1. `knot-update` crate: feed, verification, versions

- [x] 1.1 Create `crates/knot-update` (workspace member, `consts.rs`, `error.rs` with `UpdateError` + `Result`, lib-only `mod` layout), add `minisign-verify` and `semver` to `[workspace.dependencies]`; verify `make build` and `make declared-check` pass
- [x] 1.2 Manifest types and parser (schema 1, unknown fields ignored, newer schema → `UnsupportedSchema`, 64 KiB cap, platform key for the running target, cumulative `security.advisories[{id, fixed_in}]` with GHSA-pattern IDs, `notes_url` repo-prefix check); verify unit tests for each case (bad advisory ID ignored, foreign `notes_url` replaced) plus a proptest that the parser never panics on arbitrary bytes
- [x] 1.3 Signature verification against the built-in key IDs (SLH-DSA `SL` only; Ed25519 keys and signatures, prehashed or legacy, refused); verify tests with fixture manifests signed by a test key: valid passes, one flipped byte → `BadSignature`, other key → `UnknownKey`, Ed25519 signature → `BadSignature`, Ed25519 key → `InvalidKey`. Test keys live under `tests/fixtures` and are never the release keys
- [x] 1.4 Version decision with `semver` (strictly newer only, prerelease ordering) and security classification (running < any `fixed_in`); verify tests for equal, older, 1.47.0-rc.1 → 1.47.0, a replayed old manifest, and running 1.45 offered 1.48.0 with an advisory fixed in 1.47.1 → security update
- [x] 1.5 Feed fetch with `ureq` (HTTPS on every redirect hop, at most 5 redirects, timeouts, `User-Agent: Knot/<version>`, size cap enforced while reading with `take(cap + 1)`) behind a small trait so tests use a local server or a fake; 404 → "no update information published", not an error; `pub_date` older than `FEED_STALE_AFTER` (60 days) logs a warning; verify tests for 404, oversize body (never buffered whole), an HTTP redirect hop refused, too many redirects, stale `pub_date`, and success
- [x] 1.6 Streamed download with size enforcement and SHA-256 check that deletes the file on mismatch; verify tests for exact match, truncated, oversize, and a wrong digest leaving no file behind

## 2. Release pipeline publishes the signed feed

- [ ] 2.1 `make-feed` bin in `knot-update`: builds `latest.json` from a version, notes URL, the previous manifest (verified before use; its advisories carried forward), new advisories, and artifact files (digests computed from the files); verify a round-trip test that its output parses with 1.2, the digests match, and prior advisories survive
- [ ] 2.2 `package.yml`: build `Knot_<ver>_aarch64.app.tar.gz` with `COPYFILE_DISABLE=1 tar -czf` (without it macOS `tar` adds `._*` AppleDouble entries, which fail the updater's archive or signature checks), upload it and add it to `SHA256SUMS`; never enable `update-test-override`, and fail if `strings` finds the override variable's name in the packaged binary; verify with a develop-push run artifact that holds the archive, `tar -tzf` shows only `Knot.app/` at the top level and no `._` entries, and the strings check ran
- [x] 2.3 Put the real public keys from 0.1 into `crates/knot-update/src/consts.rs`; verify a test that both parse as minisign SLH-DSA (`SL`) public keys
- [ ] 2.4 `release.yml` jobs `feed-manifest` (no environment), `feed-sign` (environment `release`, Akeyless item `/pilgrimage/ci/knot/updater-signing`, pinned+checksummed minisign 2 signing with `-x latest.json.minisig`, key in `$RUNNER_TEMP` under `umask 077`, a `jq` check before signing that the manifest's `version` equals the tag without its `v` and every artifact URL is this release's asset URL `https://github.com/pilgrimagesoftware/Knot-App/releases/download/<tag>/…`, `minisign -V` self-check, `if: always()` key deletion, no fallback secret) and `feed-publish` (no environment) per design D9, after `package`, before `homebrew`; verify with `actionlint`, `make pins-check`, a check that `feed-sign` has no `cargo`/`make`/`run:` step beyond the documented ones, a `jq` check test against a manifest with a wrong version and one with a foreign URL (both refused), and a dry run on a throwaway `v*` tag in a fork or a `workflow_dispatch` dry-run input that skips the upload
- [ ] 2.5 `resign-feed.yml` (`workflow_dispatch`: advisory ID + `fixed_in`) re-signing the **current latest** manifest through 2.4's jobs, refusing any ref that isn't a `v*` tag; verify with `actionlint` and a dry run whose output manifest keeps the original digests and prior advisories and adds the new one
- [ ] 2.6 Document key custody (Akeyless, roles, claims), rotation (D4) including the "v99 outranks the rotation release, delete it" limit, the `release` environment, the `knot-ci` app and why psw-ci has no access to Knot-App, the tag, `develop` and `main` rulesets (who can bypass, who approves release PRs), Prepare Release dispatched on `main`, the 2.9 bootstrap, the public-on-Free assumption, and re-sign dispatch on the tag ref in `CONTRIBUTING.md` - Releases; verify the documented commands match the workflow steps
- [ ] 2.7 PR to `pilgrimagesoftware/github-actions`: port sweetrpg/github-actions PR #22 into `rust-prepare-release.yaml`, `rust-tag-release.yaml`, `rust-release.yaml` (`environment: release`, `id-token: write`, pinned Akeyless step `a24ec175… # v1.3.2`; tag-release resolves the merged `release/*` PR for `github.sha` against `inputs.release-branch`). The CI app is an input, not hard-wired psw-ci: `ci-app-id` and `ci-app-key-item` inputs, plus an optional `ci-app-private-key` secret kept only for callers still on a GitHub secret. Prepare Release is dispatched on `main` (D12): a job without the environment checks out `develop`, runs `cargo set-version` and `git-cliff`, and uploads the changed files plus the `develop` SHA; the token job (on `main`, in `release`) refuses any path outside an allow-list (`Cargo.toml` files, `Cargo.lock`, `CHANGELOG.md`), creates `release/x.y.z` at that SHA and commits the files with GraphQL `createCommitOnBranch`, then opens the PR with auto-merge. Every `knot-ci` write goes through the API so commits are signed by GitHub as `knot-ci[bot]` (`main` has `required_signatures`): tag via `git/refs`, merge-back via `POST /repos/{owner}/{repo}/merges` (a 409 conflict fails the job for the maintainer to merge by hand), cask via `createCommitOnBranch`. Token jobs run no project or dependency code and never check out `develop`. Verify with `actionlint`, a check that no token job has a `cargo`/`cargo install`/`make`/`git commit`/`git push` step, a test caller run whose release commit shows "Verified", and an allow-list test with an extra file (refused)
- [ ] 2.8 Knot-App: bump the three `rust-*` pins to 2.7's merged SHA, pass `ci-app-id: ${{ vars.KNOT_CI_APP_ID }}` and `ci-app-key-item: /pilgrimage/ci/knot/app` and no `secrets:` for the CI app, `prepare-release.yml` refuses to run unless `github.ref` is `refs/heads/main`, add `id-token: write` to `prepare-release.yml` and `tag-release.yml`, move `tag-release.yml` to `push` on `main`, give `release.yml`'s `homebrew` job the Akeyless pattern with `knot-ci`; verify `actionlint`, `make pins-check`, `grep -rn 'PSW_CI\|psw-ci' .github/workflows/` finds nothing, and the release after the bootstrap (2.9) shows the Akeyless step succeeding in prepare, tag, release and homebrew
- [ ] 2.9 Right after 2.8 merges into `develop`, the maintainer does 0.2 (c) and (d): psw-ci leaves Knot-App's `develop` bypass and its installation. Bootstrap, once: `main` still has the old `prepare-release.yml` until a release carries 2.8 there, so that release is prepared by hand: on a fresh `develop` checkout the maintainer runs the same `cargo set-version` and `git-cliff` commands as the workflow, commits signed, pushes `release/x.y.z`, opens the PR to `main` and merges it through the admin bypass. The push to `main` then runs the new `tag-release.yml`, and the tag runs the new `release.yml`, both on `knot-ci`. From the next release on, Prepare Release is dispatched on `main`. `feed-sign` (2.4) is not enabled before 0.2 (c)-(d). Verify: the `develop` ruleset's bypass list has no integration 4234816, a psw-ci installation token minted in another org repo gets 404 on `repos/pilgrimagesoftware/Knot-App`, and the bootstrap release's tag and merge-back commits show "Verified"

## 3. App: checks, announcements, settings, menu

- [x] 3.1 `crates/knot/src/app_updates.rs` global with the D10 state enum, scheduler (first-check delay, 24 h interval, constants in `consts/integrations.rs`), results through `repaint_poll_tick`; verify tests with a fake feed: check after the delay, failure retried next interval, no request while the setting is off
- [x] 3.2 Persisted settings `auto_check_updates` (default true), `skipped_update_version`, `announced_update_version`; verify settings-persistence tests for defaults, round-trip, and a pre-existing store without the keys
- [x] 3.3 Announce-once notification, skip logic, and security override (a security update is announced even when skipped); verify tests for every `app-updates` scenario under "announced once", "skip", and "security updates"
- [x] 3.4 Knot > Check for Updates… after About Knot (macOS), disabled while busy; verify the app-menu tests for placement, no key equivalent, and disabled state
- [x] 3.5 Settings General → Updates section (switch + Check Now) after Notifications; update the existing "four sections" test to five; verify the settings-ui tests
- [x] 3.6 Update window: versions, notes link, security label + advisory IDs (only those whose `fixed_in` is newer than the running version), `pub_date` on on-demand results, Install / Remind Me Later / Skip This Version (no Skip for security), up-to-date and failure states, Homebrew command with copy control, release page button on Linux/Windows; all text through `l10n::t`; verify render tests per state and l10n-key tests
- [x] 3.7 Homebrew detection (D7), command shown is a compile-time constant; verify tests with a temp prefix: Caskroom present + `/Applications` path → Homebrew, Caskroom absent → direct, Caskroom present but bundle elsewhere → direct
- [x] 3.8 Log every check result, verification failure, and install outcome; verify log assertions in the 3.1 and 4.x tests

## 4. macOS install

- [x] 4.1 Writability pre-check of the bundle's parent and the staging folder on the same volume; staging created with exclusive create, mode 0700, refusing an existing path or symlink; verify tests with a read-only temp parent → `NotWritable` and no download, and with a pre-existing staging dir and a planted symlink → refused
- [x] 4.2 Safe tar.gz unpack into staging (reject absolute paths, `..`, and entries outside `Knot.app/`); verify tests with crafted archives for each rejection
- [x] 4.3 Bundle checks: identifier, version, code-signature validity, Team ID match when the running bundle has one; verify tests on fixture bundles (ad-hoc signed in the test, tampered after signing, wrong identifier, wrong version, running bundle with a Team ID vs. ad-hoc new bundle → refused)
- [x] 4.4 Install and Restart through the normal quit path (quit warning honoured; cancel leaves everything untouched); verify a test that cancelling the quit warning leaves staging and the bundle unchanged
- [x] 4.5 `--finish-update <staging> --wait-pid <pid>` helper mode handled before the UI starts: accept only a canonical `<bundle parent>/.Knot.app.update-*` path owned by the user and not a symlink, re-run 4.3's checks right before renaming, wait (30 s cap), two renames with rollback, `open`, delete the previous bundle, write `update-result.json`; next launch reads and reports it; verify tests on temp bundles for success, failure of the second rename (rollback), the parent never exiting (timeout, no swap), a path outside the bundle parent, a symlinked staging dir, and a staged bundle altered after verification (all refused, nothing renamed)
- [ ] 4.6 Verify on a real install that an in-app update leaves no `com.apple.quarantine` attribute (`xattr -l`) and the new version launches without a Gatekeeper prompt; record the result in the PR
- [x] 4.7 Docs: `docs/site/latest/install.md` and README gain "Updating" (in-app, Homebrew → `brew upgrade --cask knot-ai`, Linux/Windows → release page) and the ad-hoc TCC re-prompt caveat; verify the docs build and links resolve

## 5. End-to-end

- [ ] 5.1 Local end-to-end against a test feed signed with a test key (the `update-test-override` cargo feature, never enabled in packaged builds): an installed older build detects, downloads, verifies, installs, and restarts into the newer build; verify by recording the steps and the final `About` version in the PR
- [ ] 5.2 Run the full gate `make fmt-check size-check declared-check pins-check lint test` and wait for green CI on all three platforms

## Workflow follow-up

- The first release containing the updater is installed manually; its upgrade notes say later releases arrive in-app.
- Before any security advisory is published, the next release is checked end to end on a real install (design Migration Plan step 3).
- Archive the change after the release that ships it.
