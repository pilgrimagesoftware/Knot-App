# Contributing to Knot (Rust port)

This repo holds the Rust port of Knot alongside the original Swift/SwiftUI app.
The Swift app under `Skwad/` is the behavioral reference; the port moves it into
the `crates/` workspace one subsystem at a time, each driven by an OpenSpec
change and tied to a spec contract.

## Before you start

- Rust toolchain is pinned by `rust-toolchain.toml` (1.100.1, with `rustfmt` and
  `clippy`). `rustup` picks it up automatically.
- `git` >= 2.30 must be on `PATH` - `knot-git` tests parse porcelain v2 output.
- Formatting uses a pinned nightly `rustfmt`, named by `RUSTFMT_NIGHTLY` in the
  `Makefile`: `rustup toolchain install $(make -s print-rustfmt-nightly)`.

## Workflow

git-flow. `develop` is the integration branch; `main` is release-only.

1. Branch from `develop`: `feature/<change>` (e.g. `feature/git-operations-port`).
   Release and hotfix branches (`release/x.y.z`, `hotfix/x.y.z`) PR to `main`.
2. For a subsystem port, work through its OpenSpec change under `openspec/changes/`.
   The spec files in `openspec/specs/` are the contract - crate module docs link
   back to them.
3. Keep commits scoped and conventional (see below).
4. Open a PR against `develop` (release/hotfix against `main`). CI
   (`.github/workflows/ci.yml`) must pass on Linux and macOS. It calls the same
   `make` targets you run locally: `rust-fmt-check`, `rust-lint`, `rust-build`,
   plus `cargo test` per crate.
5. PRs merge with a merge commit or rebase - never squash - so Conventional
   Commit prefixes survive in history.

## Running checks locally

```bash
make             # fmt + size + clippy + test + build for the whole workspace

# or individually
make fmt         # reformat with the pinned nightly
make fmt-check   # verify formatting
make size-check  # fail on any .rs file over 500 lines
make pins-check  # fail on a workflow `uses:` not pinned to a commit SHA
make lint
make test
make build
```

`make fmt` reformats with the pinned nightly; `make fmt-check` is the read-only
check CI runs. Run `make fmt` before committing.

`make lint` also runs the lint ratchet (`scripts/clippy-ratchet.sh`). A few
clippy lints are counted rather than denied, because the workspace still has
some: `unwrap_used`, `expect_used` (tests may unwrap), `let_underscore_must_use`,
`print_stderr`, `print_stdout`, and the total of `clippy::pedantic`. Their
counts are kept per platform in `ci/clippy-baseline.macos.json` and
`ci/clippy-baseline.linux.json` (CI checks Linux), and may only go down:

- `clippy ratchet: unwrap_used has 75 warning(s), above the baseline of 74`
  lists that lint's warnings. Fix the new one. If it truly cannot be avoided,
  raise the baseline in the same PR and say why there.
- `clippy ratchet: unwrap_used is down to 73 from 74 - lower the baseline to 73`
  means a warning was fixed. Lower the number in the baseline file, so the fix
  can't quietly come back.

`scripts/clippy-ratchet.sh --measure` prints the current counts. Lints with no
warnings left are denied outright in the workspace's `[workspace.lints.clippy]`
table instead. Every crate must inherit that table with `[lints]` /
`workspace = true` in its `Cargo.toml`; `scripts/check-crate-lints.sh`, part of
`make lint`, fails for a crate that doesn't, so a new crate can't opt out.

CI also builds from `Cargo.lock` as committed (`--locked`) and runs
`cargo audit` against it, so a published RustSec vulnerability in a locked
dependency fails the `audit` job. Every third-party action and reusable
workflow is used at a full commit SHA with its version in a comment
(`uses: actions/checkout@<sha> # v7.0.1`); Dependabot's `github-actions`
updates move both. A new `uses:` must follow the same form, or
`make pins-check` fails.

### Error reporting

`SENTRY_DSN` compiled in at build time turns on the error reporting setting. A debug build without one reads it at run time; a release build never does, so a variable you export for your own project can't redirect Knot's reports. Release builds take it from the `SENTRY_DSN` secret, and `package.yml` uploads the dSYM for a tagged build with `SENTRY_AUTH_TOKEN`.

## Commit messages

[Conventional Commits](https://www.conventionalcommits.org/). Use the crate name
as the scope:

```
feat(knot-git): parse ahead/behind from status
fix(knot-discovery): debounce watch events per folder
docs(openspec): archive worktree-management-port change
build(rust): add dependabot config
```

## Architecture decisions

Non-trivial design choices get an ADR under `docs/adr/`. Run `/adr "<title>"` or
copy `docs/adr/0000-template.md`. Index: `docs/adr/README.md`.

## Changelog

User-facing changes go under `## [Unreleased]` in `CHANGELOG.md` in the
Keep a Changelog format (Added / Changed / Fixed / Removed).

## Releases

Three workflows automate the git-flow release cycle for the Rust workspace,
calling the reusable `pilgrimagesoftware/github-actions` `rust-*-release` workflows:

1. **Prepare Release** (`prepare-release.yml`, manual dispatch) - bumps every
   crate's version with `cargo-edit`, regenerates `CHANGELOG.md` with
   `git-cliff`, and opens a `release/x.y.z` PR against `main`.
2. **Tag Release** (`tag-release.yml`) - fires when a `release/*` (or
   `hotfix/*`) PR merges into `main`; tags the merge commit `vX.Y.Z`.
3. **Release** (`release.yml`) - fires on that tag push; runs the workspace
   test suite, cuts a GitHub Release with `git-cliff`-generated notes, and
   merges `main` back into `develop` so the two branches stay in sync. It then
   calls **Package** for the tag and attaches the build, its SBOM and
   `SHA256SUMS` to the release.

These need `PSW_CI_APP_ID` / `PSW_CI_PRIVATE_KEY`, organization secrets on
`pilgrimagesoftware` and available to this repo (a GitHub App
with `contents: write` + `pull-requests: write`, installed on this repo) before
Prepare/Tag Release can run - they mint a bot token so the release commit and
the develop merge-back satisfy branch protection. No crate here publishes to
crates.io (`publish-to-crates-io: false`).

**Package** (`package.yml`) builds the application itself with
[`cargo-packager`](https://docs.rs/cargo-packager), configured in
`crates/knot/Cargo.toml` under `[package.metadata.packager]` - the same
arrangement the other pilgrimagesoftware Rust apps use. It runs:

- on every merge into `develop`, keeping `Knot.app` and the DMG as a workflow
  artifact for 30 days;
- from `release.yml` for a tag, which also attaches
  `Knot_<version>_aarch64.dmg` to the GitHub Release.

Next to the DMG, each run writes `Knot_<version>_aarch64.cdx.json`, a
CycloneDX 1.5 SBOM of the `knot` crate and everything it links (from
[`cargo-cyclonedx`](https://github.com/CycloneDX/cyclonedx-rust-cargo),
build dependencies excluded), and `SHA256SUMS`, covering the DMG and the SBOM.
Both go into the workflow artifact and onto the release.

macOS on Apple Silicon is the only target: the app links AppKit through
`objc2`. Signing and notarization happen when the Apple secrets are set -
`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`,
`APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`, which cargo-packager reads from
the environment and cannot take from the manifest. Without them it packages
unsigned, which runs locally but is not distributable. Locally:
`make package`, after `cargo install cargo-packager --locked`.

## License

By contributing you agree your work is licensed under AGPL-3.0-only, matching the
project.
