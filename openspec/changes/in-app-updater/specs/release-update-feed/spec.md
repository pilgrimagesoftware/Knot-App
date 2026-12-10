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

The manifest SHALL state the release version, its publication time, the release notes URL, whether it
is a security update and its advisory identifiers, and, for each platform with an artifact, the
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

The updater private key SHALL be available only to the release workflow's signing step, through an
environment that develop pushes and pull requests can't use. It SHALL NOT be written to logs, artifacts
or the workspace after the step finishes.

#### Scenario: Pull request run

- **WHEN** the package workflow runs for a pull request or a develop push
- **THEN** it has no access to the updater signing secret and produces no manifest

### Requirement: A manifest can be re-signed to flag a security update

The maintainers SHALL be able to republish a release's manifest with the security flag and advisory
identifiers added, without rebuilding or changing its artifacts. The republished manifest SHALL go
through the same signing and self-check as a release.

#### Scenario: Advisory published after the release

- **GIVEN** 1.47.1 shipped unflagged and its advisories are published later
- **WHEN** a maintainer runs the re-sign workflow for v1.47.1 with the advisory identifiers
- **THEN** 1.47.1's `latest.json` is replaced by a signed manifest flagging it as a security update, with the same artifact digests
