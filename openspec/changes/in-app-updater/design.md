# Design

## Context

See proposal.md for why. The facts that shape the design:

- Releases: `package.yml` uploads `Knot_<ver>_aarch64.dmg`, a CycloneDX SBOM, `SHA256SUMS`, a Linux
  `tar.gz` and a Windows `zip` (plain binary archives) to the GitHub Release. `release.yml`'s
  `homebrew` job then renders `packaging/homebrew/knot-ai.rb.in` into `pilgrimagesoftware/homebrew-tap`.
  macOS builds are arm64 only.
- Signing: `crates/knot/Cargo.toml` sets `signing-identity = "-"`. The repo has no Apple secrets, so every
  release is ad-hoc signed and not notarized. The cask strips quarantine in `postflight`, and the
  README tells DMG users to run `xattr -d` and `codesign --sign -`. Developer ID signing is open
  security finding M5b and needs a maintainer decision.
- Swift reference (`d0a84963^`): Sparkle's `SPUStandardUpdaterController` with defaults. `SUFeedURL` was
  `…/releases/latest/download/appcast.xml`, `SUPublicEDKey` an EdDSA key. A menu item after About and a
  General → Updates toggle.
- Existing pattern: `crates/knot/src/adapter_updates.rs` (a global, announce-once, settings-tab dot,
  constants in `consts/integrations.rs`) for ACP adapters. HTTP in the workspace is `ureq` 3
  (rustls), hashing is `sha2`, and macOS APIs come from `security-framework`.

## Goals / Non-Goals

**Goals:**
- A trust chain that doesn't depend on Apple signing: one ed25519 key the project controls signs a
  manifest that pins every artifact's digest.
- Works today with ad-hoc builds. Gets stricter automatically once a Developer ID lands.
- No new hosting, no new service, no new runtime. GitHub Releases is the feed.

**Non-Goals:**
- Self-install on Linux or Windows. Delta updates. Channels. Silent install.

## Decisions

### D1. A small purpose-built updater, not a framework

`crates/knot-update` is a new runtime-agnostic library with a synchronous API, called from background
tasks: fetch, verify, compare, download, stage, install. The UI lives in `crates/knot`.

Alternatives:
- **Sparkle through FFI.** It's proven, but it means embedding an Objective-C framework in the
  cargo-packager bundle, an XPC installer, an XML appcast and `generate_appcast` in CI. It's macOS only,
  and its installer expects a Developer ID to compare against. It's heavier than the problem.
- **`cargo-packager-updater`.** Same ecosystem as our packager and minisign signatures, but it
  pulls in its own HTTP stack, and its Windows and Linux paths need NSIS/MSI and AppImage, which we
  don't build. On macOS it's roughly D3 + D6 with less control over verification order.
- **`self_update`.** It replaces a single binary. On macOS that breaks the app bundle's code-signature
  seal, and by default it pulls in `reqwest`.
- **No updater.** Allowed by the issue, but it blocks publishing advisories, which needs a way to
  deliver fixes.

The code we own is small: parse, verify, compare, rename. Each step is a pure function or one
syscall and can be unit tested. That beats adapting a framework's trust model to ad-hoc signing.

### D2. Feed: a JSON manifest on GitHub's `latest/download` URL

`https://github.com/pilgrimagesoftware/Knot-App/releases/latest/download/latest.json` plus
`latest.json.minisig`, the same hosting Sparkle used. It costs nothing and needs no new service, and
"latest" moves when a release is published. Schema (version 1):

```json
{
  "schema": 1,
  "version": "1.47.0",
  "pub_date": "2026-12-15T17:00:00Z",
  "notes_url": "https://github.com/pilgrimagesoftware/Knot-App/releases/tag/v1.47.0",
  "security": { "advisories": [{ "id": "GHSA-xxxx-xxxx-xxxx", "fixed_in": "1.46.2" }] },
  "platforms": {
    "darwin-aarch64": { "url": "…/Knot_1.47.0_aarch64.app.tar.gz", "size": 61234567, "sha256": "…" },
    "linux-x86_64":   { "url": "…tar.gz", "size": 0, "sha256": "…" },
    "windows-x86_64": { "url": "…zip",    "size": 0, "sha256": "…" }
  }
}
```

`security.advisories` is **cumulative**: every manifest carries every advisory published so far, each
with the first version that fixes it (`fixed_in`). `make-feed` copies the previous release's list
forward and adds new entries. Knot labels an offer a security update when the running version is
older than the `fixed_in` of any entry, not when the offered release "is" a security release. That
covers the case a per-release flag misses: 1.47.1 fixes a bug, 1.48.0 is already latest, and a user
on 1.45 is offered 1.48.0. With a per-release flag that offer would be unflagged and skippable.
Entries a running version already has the fix for are ignored. Advisory IDs must match the GHSA pattern
(`GHSA-xxxx-xxxx-xxxx`, lowercase base32 groups), or the entry is ignored and logged. `notes_url` must start
with `https://github.com/pilgrimagesoftware/Knot-App/releases/`, or Knot falls back to the release page URL
built from the version. Nothing from the manifest is made into a link unchecked.

Unknown fields are ignored, and a `schema` above the supported one is a failed check (the
`release-update-feed` spec). Caps: the manifest is at most 64 KiB, enforced while reading (`take(cap + 1)`,
so an oversize body is never buffered whole), and a download is at most its manifest `size`, which must
not exceed 512 MiB. Every request, including each redirect hop (release assets redirect to
`objects.githubusercontent.com`), must be HTTPS, and at most 5 redirects are followed. Requests send
`User-Agent: Knot/<version>` and nothing else that identifies the user.

**Test override.** The feed URL and test public key can be overridden by an environment variable only in
builds with the cargo feature `update-test-override`, which is off by default and never enabled by
`package.yml`. It isn't tied to `debug_assertions`, because that follows profile settings and a release
profile can turn it on. CI checks that the packaged binary doesn't contain the override variable's name
(task 2.2), so a shipped binary can't be pointed at another feed or key.

**No feed yet.** Until the release workflow publishes `latest.json` (rollout, D12), the latest release
has no such asset and the request returns 404. Knot treats that as "no update information published"
rather than an error: a scheduled check logs it at info level and an on-demand check says so plainly. A
404 never shows as a failure. A feed that exists and fails verification is still a failure.

### D3. Signatures: minisign 2 (SLH-DSA) with `minisign-verify`

The whole manifest file is signed. Because the manifest carries each artifact's SHA-256 and size,
one signature covers everything Knot will run.

- `minisign-verify` is MIT, has no dependencies and is verify-only, so the signing code never ships in
  the app. Minisign's file format and CLI (`minisign`, `rsign2`) are standard, so CI signs with a
  stock tool and anyone can verify a release by hand with the published public key.
- The verifier only accepts SLH-DSA-SHA2-128s public keys and signatures (algorithm `SL`, what
  minisign 2 writes by default) whose key IDs are built into `knot-update`'s `consts.rs`. Ed25519 keys
  (`Ed`) and signatures, prehashed (`ED`) or legacy (`Ed`), are rejected; the algorithm tag is checked
  before the verifier sees the key or signature. SLH-DSA is post-quantum and its security rests only on
  SHA-2, at the cost of size: a signature is 7856 bytes, about 10.6 KB as a `.minisig` file, so the
  feed reads up to 16 KiB of signature (maintainer decision, 2026-12-11, replacing Ed25519).
- We considered raw `ed25519-dalek`, but we would have to invent a signature file format, and
  maintainers couldn't verify one with a standard tool.

### D4. Key custody and rotation

- **Two keypairs**, both generated offline by the maintainer with minisign 2's `minisign -G` (SLH-DSA
  by default): *primary* (key ID `3EB65D747982B246`) and *backup* (`594D5BE8295D73F6`). Both public keys are built into the binary.
- **Primary secret key and password** are stored in Akeyless, not in GitHub, as one static secret
  (D12) readable only by an Akeyless role whose JWT auth method is bound to GitHub OIDC claims for this
  repository, the `release` environment and a tag ref. No GitHub secret ever holds them, so no workflow
  can read them except through that OIDC exchange. An offline copy goes in the maintainer's password
  manager.
- **Who can reach the key:** a job in environment `release` running on a `v*` tag ref. The environment's
  deployment policy (`main` and tag `v*` only) decides which refs can enter it. The Akeyless role's bound
  claims (`ref_type` = `tag`) narrow the signing key to tag runs. A **ruleset on `refs/tags/v*`**
  (create, update and delete restricted; bypass = the `knot-ci` app and the maintainer) decides who can
  produce such a ref, because the deployment policy matches tag *names* and would otherwise accept a `v*`
  tag that any `contents: write` token pushed onto an edited `release.yml`. There's no required
  reviewer on the environment (maintainer decision, 2026-12-10): tags come from automation.
- **Who can reach the bypass (Option 1+, maintainer decision 2026-12-10).** The ruleset is only as strong
  as its bypass actor, so the bypass identity is a **Knot-only GitHub App, `knot-ci`**, installed on
  Knot-App and `homebrew-tap` only, whose key lives only in Akeyless behind a role bound to
  `repository=pilgrimagesoftware/Knot-App` and `environment=release`. It does every Knot-App write:
  Prepare Release (branch + PR), tagging, the merge-back, and the cask push. The shared PSW CI app
  (psw-ci) leaves Knot-App's write path entirely: it is removed from the `develop` ruleset bypass and its
  installation no longer includes Knot-App. Without that, its key (bound only to `repository_owner`, and
  still an org secret) would reach Knot-App through a direct `develop` push or a release PR it opens and
  merges itself, and the next push to `main` would tag and sign.
- **What still reaches `release`, and who reviews it (option (a), maintainer decision 2026-12-11).** Only
  `main` and `v*` tags enter `release`; `develop` doesn't. `develop` merges with no approval, and two
  third-party apps installed on every org repo can open and merge PRs there (one can edit workflows), so
  a workflow that reached `develop` must never run in `release`. Prepare Release is dispatched on `main`
  and reads `develop` only in a job outside the environment (D12). `main` takes PRs only with one approving
  review, stale approvals dismissed (set 2026-12-10). Release and hotfix PRs are opened by `knot-ci`, so the
  maintainer can approve them; a PR the maintainer's own account opens merges only through the admin
  bypass. Jobs that hold a `knot-ci` token run no project or dependency code (D12), so a compromised
  crate can't read the token from the runner's memory.
- **Assumption: Knot-App is public on the org's Free plan.** On Free, environment deployment policies
  and rulesets are enforced only on public repositories. Every control above depends on them. Making
  Knot-App private, or changing the org's plan, needs this design re-checked first (CONTRIBUTING notes it,
  task 2.6).
- **The backup secret key** never goes into CI. It's offline only.
- **Rotation after a compromise:** the maintainer signs the next release with the backup key. That release
  removes the compromised public key and adds a new backup. Installed copies trust the backup key, so the
  rotation reaches them through the normal update path. There's no way to revoke a key inside
  copies that never update. That limit is accepted and documented.
- **Routine rotation:** the same steps, without the incident.
- **Limit of rotation:** anyone holding the compromised primary key and release-asset write access can
  publish a manifest for "v99", which outranks the rotation release under D5. The remedy is deleting
  that release (so `latest` moves back) before installed copies check. `CONTRIBUTING.md` documents this
  (task 2.6).

This is the ADR candidate (draft kept outside the repo until the maintainer approves it).

### D5. Version comparison with `semver`

Knot's versions come from `CARGO_PKG_VERSION`, which is semver. The `semver` crate (dtolnay, no
dependencies) orders prereleases correctly. `adapter_update.rs`'s `version_cmp` deliberately doesn't,
and isn't reused. Strictly greater means newer. Everything else is up to date, which also rejects a
replayed old manifest.

### D6. macOS install, and what ad-hoc signing means for it

1. **Pre-check.** The running bundle is located from `current_exe()`. If its parent folder isn't writable
   by the user, Knot doesn't download and offers the release page (spec: a failed install leaves the
   running copy intact).
2. **Download** to a staging folder next to the bundle, `<parent>/.Knot.app.update-<version>/`, on the
   same volume so the final `rename(2)` is atomic. The folder is created with exclusive create
   (`mkdir` mode 0700, failing if anything already exists there). An existing path, including a symlink,
   is refused, never reused or followed: another local user or process could have planted it. Stream to
   disk while hashing, enforce `size`, then compare the SHA-256.
3. **Unpack** the tar.gz into a new 0700 `unpacked/` folder in staging (reject absolute paths, `..`, and
   entries outside `Knot.app/`), check it (step 4), then delete it. What stays in staging is the signed
   record the helper needs: `latest.json`, `latest.json.minisig` and the archive.
4. **Check the bundle.** `CFBundleIdentifier` must equal the running one. `CFBundleShortVersionString`
   must equal the manifest's `version`. `codesign --verify --deep --strict` must pass (through
   `SecStaticCodeCheckValidity` from `security-framework` if its binding exposes it, otherwise
   `/usr/bin/codesign` run off the render path). **When the running bundle has a
   Team ID** (that is, a Developer ID was adopted under M5b), the new bundle's Team ID must match, so an
   ad-hoc bundle is refused. That is the "stricter once a Developer ID lands" behaviour, it needs no
   setting, and it's a requirement in `app-updates` with its own scenario.
5. **Confirm.** On Install and Restart, Knot runs its normal quit path, including the quit warning, so
   agents shut down as usual.
6. **Swap.** Just before exiting, the running binary starts itself detached as a helper:
   `<current_exe> --finish-update <staging> --wait-pid <pid>`. Verification in step 4 can come hours
   before the swap (the `Ready` state), and any local process can invoke the helper, so the helper
   trusts nothing it's given. It accepts only a staging path whose canonical form is
   `<running bundle's parent>/.Knot.app.update-*`, owned by the user, mode 0700, not a symlink, and works
   on that canonical path from then on (cleanup included). Inside it, only the signed record counts: the
   helper verifies `latest.json.minisig` against the built-in keys again, requires the manifest's
   `version` to be the one it was passed (strictly newer than its own), and after the parent exits it
   unpacks the archive itself into a fresh 0700 `unpacked/` folder it creates (refusing one that exists),
   hashing the bytes as it reads them and refusing the result unless size and SHA-256 match the manifest.
   A bundle merely present in staging is never installed, so a same-user process can't use the helper to
   swap in an ad-hoc bundle with Knot's identifier: without a release key it can't produce the record.
   Then it re-runs the identifier, version and code-signature checks from step 4 on what it unpacked.
   Any failure leaves both bundles untouched. That costs one more unpack (~60 MiB) at quit, and removes
   the gap between verification in step 4 and the swap. The helper waits for the parent to exit
   (30 s cap), then exchanges the staged bundle and `Knot.app` in one `renamex_np(RENAME_SWAP)` call,
   so there's never a moment with no `Knot.app` and nothing to roll back: the old bundle ends up in the
   staging folder, which is deleted. It starts the new copy with `open`. On a volume without swap support
   (`ENOTSUP`: HFS+, some network and FAT volumes) it falls back to two renames: `Knot.app` to
   `.Knot.app.previous`, then the staged bundle into place, deleting the previous bundle afterwards. If
   the second rename fails, it renames the previous bundle back and starts that. If that rollback fails
   too, the report gives both errors and names `.Knot.app.previous`, the old bundle, so it can be renamed
   back by hand. The old binary is the helper, so the argument contract never crosses
   versions. The running executable's inode survives the rename on macOS. The helper writes its outcome
   to `update-result.json` in Knot's data folder, atomically (a temp file in the same folder, then a
   rename). On the next launch Knot reads it, logs it, and shows a failure if there was one. A report
   that's corrupt, unreadable or was never finished is shown as "the last update didn't finish", not
   treated as no update. If the write fails, the helper still reopens Knot and logs the failure to
   `update-helper.log` in Knot's log folder (#599).

**Gatekeeper and quarantine:** Knot isn't sandboxed and doesn't set `LSFileQuarantineEnabled`, so
files it downloads with `ureq` carry no `com.apple.quarantine` attribute, and Gatekeeper doesn't
assess the replaced bundle on launch. A test checks this assumption (task 4.6). The CI artifact is
already ad-hoc signed, so the README's manual `codesign --sign -` step isn't needed after an
in-app update.

**What ad-hoc signing costs:** with no Team ID, macOS keys privacy (TCC) grants such as Local Network
to the code hash, so each update may ask for them again. Fixing that needs M5b. The docs say so.

**What skipping quarantine costs:** an in-app update bypasses quarantine and Gatekeeper by design. The
update key is therefore the whole trust chain: anyone who can sign a manifest gets code execution on every
installed copy after one click on Install. That's why the key never sits in a job that runs project or
dependency code (D9), why tags that reach it are restricted (D4), and why M5b's Team ID pinning
is worth having as a second, independent check.

### D7. Homebrew detection

The cask copies `Knot.app` into `/Applications`, so the path alone shows nothing. Knot counts as
Homebrew-installed when a `Caskroom/knot-ai/` folder exists under `$HOMEBREW_PREFIX` (if set),
`/opt/homebrew` or `/usr/local`, **and** the running bundle is `/Applications/Knot.app` or
`~/Applications/Knot.app`. A user who installed with the cask and later dragged a DMG over it still gets
pointed to `brew upgrade`. That's correct, because Homebrew still owns that install. The cask
must not set `auto_updates true`: with it, `brew upgrade` skips the cask unless `--greedy`, which
would conflict with "use brew".

Anyone who can create `Caskroom/knot-ai/` under one of those prefixes can make a direct install look
like a Homebrew one. The only effect is that in-app install is suppressed. The command shown is a
compile-time constant (`brew upgrade --cask knot-ai`), never built from the path or environment, and the
release page link stays in the window.

### D8. Linux and Windows: announce only

Their artifacts are bare binaries the user put somewhere we know nothing about. Replacing a running
`.exe` and handling package-manager installs on Linux are each their own projects. They announce and
open the release page, and their manifest entries still exist so a later change can install there.

### D9. Release workflow

- `package.yml` (macOS): after cargo-packager, `tar -czf Knot_<ver>_aarch64.app.tar.gz -C <out> Knot.app`,
  upload it, and add it to `SHA256SUMS`. It never enables `update-test-override`, and a step fails the
  job if `strings` finds the override variable's name in the packaged binary (D2).
- `release.yml` gains three jobs after `package` and before `homebrew`. The split keeps the signing key
  away from any job that builds or runs project or dependency code (`cargo` runs every dependency's
  `build.rs`):
  1. `feed-manifest` (no environment, `contents: read`): builds and runs `make-feed` against the
     release's downloaded assets (digests recomputed from the files, not trusted from `SHA256SUMS`), and
     uploads `latest.json` as a workflow artifact. It also extracts the primary public key from
     `crates/knot-update/src/consts.rs` into an artifact file, so the signing job doesn't need to build
     anything to self-check.
  2. `feed-sign` (environment `release`, `id-token: write`, `contents: read`, nothing else): downloads
     the artifacts, installs minisign 2 (SLH-DSA signing needs 2.0 or later) from a pinned release URL and checks its SHA-256 against a constant in
     the workflow, fetches the signing key with the pinned Akeyless action (`export-secrets-to-environment:
     false`; the value is masked with `::add-mask::`), writes it to `$RUNNER_TEMP` under `umask 077`, signs
     with `minisign -S -x latest.json.minisig -t "knot <version>"` (minisign 2 would otherwise name the
     file `.minisig2`), verifies with `minisign -V` against the extracted public
     key, and uploads `latest.json.minisig` as an artifact. An `if: always()` step deletes the key file.
     No code other than checkout/artifact actions, the Akeyless action and the pinned signer runs while the
     key is present. The job fails if the Akeyless fetch returns nothing. There is no fallback to a
     GitHub secret for this key.
  3. `feed-publish` (no environment, `contents: write`): uploads `latest.json` and the signature to the
     release in one job run.
- `resign-feed.yml` (`workflow_dispatch`: advisory ID and `fixed_in`, repeatable) rebuilds **the current
  latest release's** manifest with the advisory added to the cumulative list (after verifying the current
  manifest's signature, so it never builds on an unverified file), then signs and uploads it
  through the same three jobs. Re-signing an older tag would never reach `latest/download` (security
  review B3). It must be dispatched **on that release's `v*` tag ref** (`gh workflow run resign-feed.yml
  --ref v1.48.0 …`), and the job refuses to run on any other ref, because only a tag ref can enter
  `release` and match the signing role's claims. Nobody should widen the environment policy or the role
  to branches to make it work from `develop`. That's the path for "advisories published after the
  fix shipped", which is exactly the plan for the 16 draft advisories.
- A manual re-run of `release.yml` (`workflow_dispatch` with `tag`) has the same constraint: dispatch it
  on the tag ref, or `feed-sign` can't get the key.
- The generator is a small Rust bin (`crates/knot-update/src/bin/make-feed.rs`) so the manifest schema has
  one definition shared with the parser. It's tested by round-tripping through the parser.

### D10. App-side state and scheduling

`crates/knot/src/app_updates.rs` holds a global modelled on `AdapterUpdates`. Its state is an enum:
`Idle | Checking | UpToDate | Available(Offer) | Downloading(progress) | Ready(Staged) | Failed(UpdateError)`.
Checks run on the background executor. Results reach the UI through the `repaint_poll_tick` chain, as
`CLAUDE.md` requires. Constants go in `consts/integrations.rs`: a 60 s first-check delay and a 24 h
interval. Persisted in the settings store: `auto_check_updates` (default true),
`skipped_update_version`, and `announced_update_version`. The last one keeps announce-once working
across restarts.

### D11. Errors

`knot_update::UpdateError` (thiserror) has one variant for each failure the UI words differently:
`Network`, `FeedTooLarge`, `UnsupportedSchema`, `BadSignature`, `UnknownKey`, `NoArtifactForPlatform`,
`DigestMismatch`, `BundleMismatch`, `CodeSignature`, `NotWritable`, `Io`. There's a crate `Result` alias.

### D12. CI credentials in Akeyless, following the sweetrpg pilot

The pilot is `sweetrpg/github-actions` PR #22 (branch `ci/release-environment`), used by
`sweetrpg/catalog-data.go` v0.27.2 (2026-12-10, Akeyless step green in all four jobs). Its pattern, per job
that needs a CI app key (shown with Knot's app and item):

```yaml
environment: release
permissions: { contents: write, id-token: write }   # plus whatever the job already had
steps:
  - name: Fetch CI app key from Akeyless
    id: akeyless
    uses: akeyless-community/akeyless-github-action@a24ec175da29f6d0b6856c4bb4190d819973ece6 # v1.3.2
    with:
      access-id: ${{ vars.AKEYLESS_ACCESS_ID }}
      access-type: jwt
      export-secrets-to-environment: false
      static-secrets: |
        - name: "${{ inputs.ci-app-key-item }}"
          output-name: "private-key"
          key: "private_key"
  - id: ci_token
    uses: actions/create-github-app-token@<pinned>
    with:
      app-id: ${{ inputs.ci-app-id }}
      private-key: ${{ steps.akeyless.outputs.private-key }}
```

What Knot ports, and where:

- **Shared workflows.** Port PR #22's changes from `go-*` into `pilgrimagesoftware/github-actions`
  `rust-prepare-release.yaml`, `rust-tag-release.yaml` and `rust-release.yaml`, in a PR to that repo.
  The app is an input (`ci-app-id`, `ci-app-key-item`), not hard-wired psw-ci; an optional
  `ci-app-private-key` secret stays for other callers still on a GitHub secret, and Knot never passes it.
  Every job that mints an app token gets `environment: release`, `id-token: write` and the Akeyless step.
  Knot-App then bumps its pins from `7d27c46a` to the merged SHA. Callers of a job with `id-token: write`
  must grant it too, so `prepare-release.yml` and `tag-release.yml` add `id-token: write` (`release.yml`
  already has it).
- **Prepare Release runs on `main`.** It's dispatched on `main`, so its token job runs main's reviewed
  workflow file. A first job, outside the environment, checks out `develop`, runs `cargo set-version`
  and `git-cliff`, and uploads the changed files with the `develop` SHA. The token job, in `release`,
  treats that artifact as data: it refuses any path outside the allow-list (`Cargo.toml` files,
  `Cargo.lock`, `CHANGELOG.md`), creates `release/x.y.z` at the `develop` SHA, commits the files with
  GraphQL `createCommitOnBranch`, and opens the PR with auto-merge. It never checks out `develop`.
- **Token jobs run no project code.** Same-job code can read the runner's memory (the tj-actions
  incident), so no job holding a `knot-ci` token builds or runs project or dependency code, before or
  after minting.
- **Commits through the API.** `main` has `required_signatures`, and a `git commit` in a workflow is
  unsigned. So every `knot-ci` write goes through the API, which GitHub signs as `knot-ci[bot]`: the
  release commit (`createCommitOnBranch`), the tag (`git/refs`), the merge-back
  (`POST /repos/{owner}/{repo}/merges`; a conflict fails the job and the maintainer merges by hand) and
  the cask commit in `homebrew-tap`.
- **Tagging moves to `push`.** Knot-App's `tag-release.yml` triggers on `pull_request: closed` to
  `main`. The pilot found that `release` refuses `refs/pull/N/merge`. So, as in the pilot,
  `tag-release.yml` triggers on `push` to `main`, and `rust-tag-release.yaml` finds the merged
  `release/*` PR for `github.sha` (`gh api repos/<repo>/commits/<sha>/pulls`, merged, base =
  `inputs.release-branch`, same-repo head) and tags that SHA. A push with no such PR tags nothing.
- **Knot-App's own jobs.** `release.yml`'s `homebrew` job mints a `knot-ci` token itself, so it gets the
  same pattern and commits as `knot-ci[bot]`. The new `feed-sign` job (D9) uses the pattern with a
  **second Akeyless item** (the minisign key and password) and a **second role**, and mints no GitHub
  token.
- **Environment.** Knot-App's `release` environment: deployment policy = branch `main`, tag `v*`
  (prepare and tagging on `main`, release, merge-back and signing on the tag). No required reviewer, no
  environment secrets.
- **No fallback for Knot.** `knot-ci` is new, so its key never exists as a GitHub secret, and Knot-App
  stops referencing `PSW_CI_*` in the same PR (task 2.8). The signing key has no fallback either.
- **psw-ci leaves.** Each release run uses the workflow files at its own ref, so once 2.8 is on `develop`
  no release run needs psw-ci. The maintainer then removes it from the `develop` bypass and from
  Knot-App's installation (task 2.9). `feed-sign` isn't enabled before that.
- **Bootstrap, once.** Prepare Release on `main` runs main's file, and `main` gets the new one only with
  the first release that carries 2.8. That one release is prepared by hand by the maintainer (same
  commands, signed commit, `release/x.y.z`, PR merged through the admin bypass). Its push to `main` and
  its tag already run the new `tag-release.yml` and `release.yml` on `knot-ci`.
- **Residual: `homebrew-tap`.** psw-ci stays installed on `homebrew-tap` for other casks, so it can still
  rewrite Knot's cask there: a changed `url` and `sha256` would send `brew install`/`brew upgrade` users
  to another download. It doesn't reach the updater, its signing key or the tag bypass, and is tracked
  separately in #590.

**Rollout.** Workflow changes (the shared workflow PR, Knot-App's pin bump, trigger change, and the
`feed-*` jobs) ship in their own PRs, merged only after the maintainer confirms the `knot-ci` app and
Akeyless setup (task 0.3). The updater client code may merge earlier. With no feed published it reports
"no update information published" (D2), not an error.

## Risks / Trade-offs

- [Freeze: an old, validly signed manifest hides a newer release] → It doesn't need a GitHub or TLS
  compromise: any `contents: write` token can mark an older release "latest" or delete `latest.json`.
  Knot can't detect the first case cryptographically. Mitigation: on-demand results show the feed's
  `pub_date`, and every check logs a warning when `pub_date` is older than 60 days
  (`FEED_STALE_AFTER` in `consts.rs`). We accept the residual risk for a desktop app with no update server
  of its own.
- [Primary key leaks from CI] → Key in Akeyless behind OIDC bound to repo, `release` environment and tag
  ref; `v*` tags restricted by ruleset; signing job runs no project code (D9); backup key offline;
  rotation in D4.
- [A Knot-App write token reaches the tag bypass] → The bypass is `knot-ci`, reachable only from Knot-App's
  `release` environment, which admits only `main` (one approval) and `v*` tags (ruleset), never `develop`
  (D4).
- [Knot-App goes private or the org changes plan] → Environment policies and rulesets may stop being
  enforced; the design must be re-checked first (D4 assumption).
- [psw-ci can still rewrite Knot's Homebrew cask, redirecting brew installs] → Outside the updater and
  its key; tracked in #590 (D12).
- [Feed gap: "latest" points to the new release before `latest.json` is uploaded] → The check fails,
  is logged without telling the user, and is retried at the next interval. Uploads happen in a single job
  run.
- [A bug in the updater can't be fixed by the updater] → Keep D6 minimal and tested. The release
  page and Homebrew always work, and the failure text links to them.
- [TCC prompts again after each ad-hoc update] → Documented. Fixed by M5b, not here.
- [Homebrew false positive] → Pointing to brew is harmless. The window also links the release page.

## Migration Plan

1. The maintainer generates both keypairs (task 0.1). The public keys go into `consts.rs`, so this
   **blocks merging** the client. The Akeyless setup, environment and tag ruleset (tasks 0.2-0.3)
   block merging the workflow changes only (D12 rollout).
2. The first release with the updater (v1.47.0 or later) is installed manually by everyone. Its upgrade
   notes say that later releases arrive in-app.
3. From the next release on, the feed is live. Before any advisory is published, that release is
   checked end to end: an installed copy detects, verifies and installs it.
4. Rollback: a release with a broken updater is fixed by a manual install of the next one. The feed
   doesn't need to change.

## Open Questions

None. Resolved 2026-12-10 by the maintainer: no required reviewer on `release` (D4 gives the reasoning);
the `v*` tag ruleset bypass is a Knot-only `knot-ci` app plus the maintainer, psw-ci leaves Knot-App, and PRs to `main` need one approval (Option 1+); `release` admits only `main` and `v*` (option (a), 2026-12-11); advisories use the cumulative
`{id, fixed_in}` model (D2).
