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
  "security": { "advisories": ["GHSA-xxxx-xxxx-xxxx"] },
  "platforms": {
    "darwin-aarch64": { "url": "…/Knot_1.47.0_aarch64.app.tar.gz", "size": 61234567, "sha256": "…" },
    "linux-x86_64":   { "url": "…tar.gz", "size": 0, "sha256": "…" },
    "windows-x86_64": { "url": "…zip",    "size": 0, "sha256": "…" }
  }
}
```

`security` is absent or `null` for normal releases. Unknown fields are ignored, and a `schema` above
the supported one is a failed check (the `release-update-feed` spec). Caps: the manifest is at most
64 KiB, and a download is at most its manifest `size`, which must not exceed 512 MiB. Requests send
`User-Agent: Knot/<version>` and nothing else that identifies the user. Debug builds accept a feed URL
and test public key override (an environment variable) for end-to-end testing. Release builds compile
the override out, so the feed and keys can't be redirected in a shipped binary.

### D3. Signatures: minisign (ed25519) with `minisign-verify`

The whole manifest file is signed. Because the manifest carries each artifact's SHA-256 and size,
one signature covers everything Knot will run.

- `minisign-verify` is MIT, has no dependencies and is verify-only, so the signing code never ships in
  the app. Minisign's file format and CLI (`minisign`, `rsign2`) are standard, so CI signs with a
  stock tool and anyone can verify a release by hand with the published public key.
- The verifier only accepts Ed25519 public keys whose key IDs are built into `knot-update`'s
  `consts.rs`. The crate's post-quantum support isn't used.
- We considered raw `ed25519-dalek`, but we would have to invent a signature file format, and
  maintainers couldn't verify one with a standard tool.

### D4. Key custody and rotation

- **Two keypairs**, both generated offline by the maintainer with `minisign -G`: *primary* and
  *backup*. Both public keys are built into the binary.
- **Primary secret key and password** are stored as GitHub Actions secrets `UPDATER_SIGNING_KEY` and
  `UPDATER_SIGNING_KEY_PASSWORD` in an environment `release` whose deployment policy allows only `v*`
  tags. PR, develop and `package.yml` runs for develop can't read them. An offline copy goes in the
  maintainer's password manager.
- **The backup secret key** never goes into CI. It's offline only.
- **Rotation after a compromise:** the maintainer signs the next release with the backup key. That release
  removes the compromised public key and adds a new backup. Installed copies trust the backup key, so the
  rotation reaches them through the normal update path. There's no way to revoke a key inside
  copies that never update. That limit is accepted and documented.
- **Routine rotation:** the same steps, without the incident.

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
   same volume so the final `rename(2)` is atomic. Stream to disk while hashing, enforce `size`, then
   compare the SHA-256.
3. **Unpack** the tar.gz into staging (reject absolute paths, `..`, and entries outside `Knot.app/`).
4. **Check the bundle.** `CFBundleIdentifier` must equal the running one. `CFBundleShortVersionString`
   must equal the manifest's `version`. `codesign --verify --deep --strict` must pass (through
   `SecStaticCodeCheckValidity` from `security-framework` if its binding exposes it, otherwise
   `/usr/bin/codesign` run off the render path). **When the running bundle has a
   Team ID** (that is, a Developer ID was adopted under M5b), the new bundle's Team ID must match. That is
   the "stricter once a Developer ID lands" behaviour, and it needs no setting.
5. **Confirm.** On Install and Restart, Knot runs its normal quit path, including the quit warning, so
   agents shut down as usual.
6. **Swap.** Just before exiting, the running binary starts itself detached as a helper:
   `<current_exe> --finish-update <staging> --wait-pid <pid>`. The helper waits for the parent to exit
   (30 s cap), renames `Knot.app` to `.Knot.app.previous`, renames the staged bundle into place, starts
   it with `open`, and deletes the previous bundle. If the second rename fails, it renames the previous
   bundle back and starts that. The old binary is the helper, so the argument contract never crosses
   versions. The running executable's inode survives the rename on macOS. The helper writes its outcome
   to `update-result.json` in Knot's data folder. On the next launch Knot reads it, logs it, and shows a
   failure if there was one.

**Gatekeeper and quarantine:** Knot isn't sandboxed and doesn't set `LSFileQuarantineEnabled`, so
files it downloads with `ureq` carry no `com.apple.quarantine` attribute, and Gatekeeper doesn't
assess the replaced bundle on launch. A test checks this assumption (task 4.6). The CI artifact is
already ad-hoc signed, so the README's manual `codesign --sign -` step isn't needed after an
in-app update.

**What ad-hoc signing costs:** with no Team ID, macOS keys privacy (TCC) grants such as Local Network
to the code hash, so each update may ask for them again. Fixing that needs M5b. The docs say so.

### D7. Homebrew detection

The cask copies `Knot.app` into `/Applications`, so the path alone shows nothing. Knot counts as
Homebrew-installed when a `Caskroom/knot-ai/` folder exists under `$HOMEBREW_PREFIX` (if set),
`/opt/homebrew` or `/usr/local`, **and** the running bundle is `/Applications/Knot.app` or
`~/Applications/Knot.app`. A user who installed with the cask and later dragged a DMG over it still gets
pointed to `brew upgrade`. That's correct, because Homebrew still owns that install. The cask
must not set `auto_updates true`: with it, `brew upgrade` skips the cask unless `--greedy`, which
would conflict with "use brew".

### D8. Linux and Windows: announce only

Their artifacts are bare binaries the user put somewhere we know nothing about. Replacing a running
`.exe` and handling package-manager installs on Linux are each their own projects. They announce and
open the release page, and their manifest entries still exist so a later change can install there.

### D9. Release workflow

- `package.yml` (macOS): after cargo-packager, `tar -czf Knot_<ver>_aarch64.app.tar.gz -C <out> Knot.app`,
  upload it, and add it to `SHA256SUMS`.
- `release.yml`: a new `update-feed` job after `package` and before `homebrew`. It runs in environment
  `release` and generates `latest.json` from the release's assets (digests recomputed from the
  downloaded files, not trusted from `SHA256SUMS`). It signs with `minisign -S -t "knot <version>"`,
  verifies with the primary public key read from `crates/knot-update/src/consts.rs` (the self-check
  in the spec), then uploads both files. It fails the job if the secret is missing.
- `resign-feed.yml` (`workflow_dispatch`: tag, advisory IDs): rebuilds that tag's manifest with
  `security` set and re-signs it the same way. That's the path for "advisories published after the fix
  shipped", which is exactly the plan for the 16 draft advisories.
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

## Risks / Trade-offs

- [Freeze: someone who can serve an old, validly signed manifest hides a newer release] → Needs GitHub
  or TLS compromise. `pub_date` is logged. We accept the residual risk for a desktop app with
  no update server of its own.
- [Primary key leaks from CI] → Environment scoped to tags, backup key offline, rotation in D4.
- [Feed gap: "latest" points to the new release before `latest.json` is uploaded] → The check fails,
  is logged without telling the user, and is retried at the next interval. Uploads happen in a single job
  run.
- [A bug in the updater can't be fixed by the updater] → Keep D6 minimal and tested. The release
  page and Homebrew always work, and the failure text links to them.
- [TCC prompts again after each ad-hoc update] → Documented. Fixed by M5b, not here.
- [Homebrew false positive] → Pointing to brew is harmless. The window also links the release page.

## Migration Plan

1. The maintainer generates both keypairs and adds the `release` environment and secrets. This
   **blocks merging** the implementation, because the public keys go into `consts.rs`.
2. The first release with the updater (v1.47.0 or later) is installed manually by everyone. Its upgrade
   notes say that later releases arrive in-app.
3. From the next release on, the feed is live. Before any advisory is published, that release is
   checked end to end: an installed copy detects, verifies and installs it.
4. Rollback: a release with a broken updater is fixed by a manual install of the next one. The feed
   doesn't need to change.

## Open Questions

- Whether the `release` environment also requires a manual reviewer approval per release. This is a
  maintainer preference. It doesn't change the specs or tasks, only one environment setting.
