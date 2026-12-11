# Spec Delta

## Purpose

Defines what every Knot release publishes for the in-app updater, and how the release workflow signs
it, so the feed Knot reads is always current, signed, and consistent with the release's artifacts.

## ADDED Requirements

### Requirement: Each release publishes a signed manifest

Every release SHALL attach a manifest, `latest.json`, and its detached signature, `latest.json.minisig`,
to its GitHub Release. Knot SHALL read them from the repository's `releases/latest/download/` URL, so
the newest published non-prerelease release is always the feed.

#### Scenario: Feed follows the newest release

- **WHEN** release 1.47.0 is published
- **THEN** `releases/latest/download/latest.json` returns the 1.47.0 manifest and its signature verifies

### Requirement: The manifest describes the release

The manifest SHALL state the release version, its publication time, the release notes URL, every
published security advisory so far with the first version that fixes it (cumulative: each release
carries the previous manifest's advisories forward), and, for each platform with an artifact, the
artifact URL, its size in bytes, and its SHA-256 digest. Its format SHALL carry a schema version so
older Knot releases can refuse a format they don't understand.

#### Scenario: macOS entry

- **WHEN** the 1.47.0 manifest is read
- **THEN** it has a `darwin-aarch64` entry whose URL, size and digest match the uploaded `Knot_1.47.0_aarch64.app.tar.gz`

#### Scenario: Unknown schema version

- **GIVEN** a manifest with a schema version newer than the running Knot understands
- **WHEN** Knot checks for updates
- **THEN** the check fails as an unsupported feed, and the log says to update manually

### Requirement: macOS releases publish an installable app archive

Every release SHALL publish the macOS app bundle as a gzip-compressed tar archive whose only top-level
entry is `Knot.app`. It is the same bundle the DMG contains, with its code signature intact.

#### Scenario: Archive matches the DMG

- **WHEN** the release's app archive and DMG are both unpacked
- **THEN** both `Knot.app` bundles have the same code-signature identifier and pass `codesign --verify --deep --strict`

### Requirement: An unsigned release fails

The release workflow SHALL sign the manifest with the updater private key after every artifact it
describes is uploaded, and SHALL fail the release if the key is missing or signing fails. It SHALL
verify the signature against the public key built into the released binary before uploading the
manifest.

#### Scenario: Missing signing key

- **GIVEN** the updater signing secret is not available to the release workflow
- **WHEN** a release runs
- **THEN** the workflow fails before uploading `latest.json`, and existing installations keep seeing the previous release's manifest

#### Scenario: Key mismatch

- **GIVEN** the signing secret doesn't match the public key in the built binary
- **WHEN** the release signs the manifest
- **THEN** the self-check fails and the manifest isn't uploaded

### Requirement: The signing key is usable only by the release job

The updater private key SHALL NOT be stored as a GitHub secret. Only the release workflow's signing job
SHALL fetch it from the secret store, through an OIDC identity bound to this repository, the `release`
environment and a tag ref. It SHALL NOT be written to logs, artifacts or the workspace, and its
temporary file SHALL be deleted when the job ends, whether the job succeeded or not.

#### Scenario: Pull request run

- **WHEN** the package workflow runs for a pull request or a develop push
- **THEN** it has no access to the updater signing key and produces no manifest

#### Scenario: Branch run can't fetch the key

- **GIVEN** a workflow running in the `release` environment on `main`
- **WHEN** it requests the updater signing key
- **THEN** the secret store refuses it, because the ref isn't a tag

### Requirement: The signing job runs no project code

No code other than the pinned signer and the actions that fetch the key and move artifacts SHALL run in
the signing job while the key is present. The manifest SHALL be generated in a separate job without
the key.

#### Scenario: Signing job steps

- **WHEN** the signing job's steps are listed
- **THEN** none of them builds or runs workspace or dependency code; the manifest arrives as an artifact from a job without the key

### Requirement: Only trusted actors can create release tags

Creating, moving or deleting a `v*` tag SHALL be restricted by a repository ruleset to the Knot-only CI
app (`knot-ci`) and the maintainer, because the release environment admits any run on a `v*` tag.

#### Scenario: Token pushes a release tag

- **GIVEN** a workflow token or personal token that isn't a ruleset bypass actor
- **WHEN** it pushes a tag `v9.9.9`
- **THEN** the push is refused, and no run on that tag can reach the signing key

### Requirement: Release credentials are reachable only from Knot-App's release environment

Every credential that can bypass the `v*` tag ruleset, or push to `develop` or `main`, SHALL be
reachable only from a job in Knot-App's `release` environment. The CI app key SHALL be stored only in
the secret store, behind an OIDC identity bound to `repository=pilgrimagesoftware/Knot-App` and
`environment=release`. No shared organization CI app SHALL be installed on Knot-App or be a bypass actor
of its rulesets, and no Knot-App workflow SHALL reference such an app's key.

#### Scenario: Release job in another organization repository

- **GIVEN** a job in the `release` environment of another `pilgrimagesoftware` repository
- **WHEN** it requests the Knot CI app key or the updater signing key
- **THEN** the secret store refuses both

#### Scenario: Shared CI app token

- **GIVEN** an installation token of the organization's shared CI app
- **WHEN** it tries to read or write `pilgrimagesoftware/Knot-App`
- **THEN** GitHub refuses it, because the app isn't installed on Knot-App

### Requirement: Only reviewed refs enter the release environment

The `release` environment SHALL admit only `main` and `v*` tags. `develop` SHALL NOT be in its
deployment policy, so no workflow file that reached `develop` without review can reach a release
credential. Prepare Release SHALL be dispatched on `main`; it reads `develop` only in a job outside the
environment. A pull request to `main` SHALL need one approving review, with stale approvals dismissed on
push. Release and hotfix pull requests SHALL be opened by the Knot CI app so that the maintainer can
approve them.

#### Scenario: Release job on develop

- **WHEN** a workflow on `develop` runs a job that names environment `release`
- **THEN** GitHub refuses to start the job, and neither Akeyless item is requested

#### Scenario: Release branch changed after approval

- **GIVEN** an approved release pull request to `main`
- **WHEN** a new commit is pushed to its branch
- **THEN** the approval is dismissed and the pull request can't merge until it is approved again

### Requirement: CI app commits are signed

Every commit, tag and merge the Knot CI app makes SHALL be created through the GitHub API, so GitHub
signs it as the app and it satisfies `main`'s required-signatures rule. The Prepare Release token job
SHALL commit only an allow-listed set of files (`Cargo.toml` files, `Cargo.lock`, `CHANGELOG.md`)
received from the job without the environment.

#### Scenario: Release commit

- **WHEN** Prepare Release opens a release pull request
- **THEN** its commit is authored by the Knot CI app and GitHub shows it as verified

#### Scenario: Unexpected file in the handover

- **GIVEN** the handover artifact holds a file outside the allow-list
- **WHEN** the token job runs
- **THEN** it fails before creating the branch

### Requirement: Jobs holding a CI app token run no project code

A job that mints a Knot CI app token SHALL NOT build or run project or dependency code, before or after
minting. Version bumps and changelog generation SHALL run in an earlier job without the environment and
hand their result over as an artifact, which the token job treats as data only.

#### Scenario: Prepare Release token job

- **WHEN** the Prepare Release token job's steps are listed
- **THEN** none of them runs `cargo`, `make`, `git commit` or `git push`, or checks out `develop`; they use only `gh` and the API

### Requirement: The signer checks what it signs

Before signing, the signing job SHALL check that the manifest's version equals the tag being released
and that every artifact URL points at that release's assets, and SHALL fail without signing otherwise.

#### Scenario: Manifest for another version

- **GIVEN** the manifest job produced a manifest whose `version` is `9.9.9` on tag `v1.47.0`
- **WHEN** the signing job runs
- **THEN** it fails before signing, and nothing is uploaded

### Requirement: An advisory can be added to the current feed

The maintainers SHALL be able to add an advisory (identifier and first fixed version) to the **current
latest** release's manifest and republish it without rebuilding or changing its artifacts. The
republished manifest SHALL keep every earlier advisory and go through the same signing and self-check
as a release. The re-sign workflow SHALL run only when dispatched on a `v*` tag ref.

#### Scenario: Advisory published after the fix shipped

- **GIVEN** 1.47.1 fixed a vulnerability unflagged, and 1.48.0 is the latest release
- **WHEN** a maintainer runs the re-sign workflow on the v1.48.0 tag with the advisory and `fixed_in` 1.47.1
- **THEN** `releases/latest/download/latest.json` is a signed 1.48.0 manifest listing that advisory with `fixed_in` 1.47.1 and the same artifact digests

#### Scenario: Dispatched on a branch

- **WHEN** the re-sign workflow is dispatched on `develop`
- **THEN** it fails before fetching the key and publishes nothing
