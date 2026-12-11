---
title: Installation
version: latest
permalink: /latest/install/
---

# Installation

Knot is a desktop workspace for running multiple AI coding agents. Download a packaged build from the [Knot releases page](https://github.com/pilgrimagesoftware/Knot-App/releases), or build the Rust application from source.

## Supported platforms

| Platform | Status | Installation path |
|---|---|---|
| macOS | Supported | Download the macOS application from [releases](https://github.com/pilgrimagesoftware/Knot-App/releases). |
| Linux (x86_64) | CI builds, lints and tests on Ubuntu | Download the `tar.gz` from [releases](https://github.com/pilgrimagesoftware/Knot-App/releases), or build from source. Other distributions are expected to work with a supported GPUI-Kit desktop environment. |
| Windows (x86_64) | CI builds and lints; several crates' tests still fail on Windows | Download the `zip` from [releases](https://github.com/pilgrimagesoftware/Knot-App/releases), or build from source. |

## Install with Homebrew

On Apple Silicon Macs:

```sh
brew tap pilgrimagesoftware/tap
brew trust pilgrimagesoftware/tap
brew install --cask knot-ai
```

Homebrew 7 refuses to load a cask from a third-party tap until you trust it (`Refusing to load cask ... from untrusted tap`), so the `brew trust` step is required. It records the tap in `~/.homebrew/trust.json` (or `$XDG_CONFIG_HOME/homebrew/trust.json`).

The cask installs `Knot.app` to `/Applications` and removes the quarantine attribute, so the quarantine steps below are not needed. Update with `brew upgrade --cask knot-ai`. There is no Linux formula yet; use the release archive.

## Download a release

1. Open [Knot releases](https://github.com/pilgrimagesoftware/Knot-App/releases).
2. Download the asset for your operating system and architecture, and `SHA256SUMS` from the same release.
3. Check the download from the folder it is in. `shasum -a 256 -c SHA256SUMS --ignore-missing` must print `OK` beside the file name. The Linux and Windows archives carry their own `<archive>.sha256` file, checked the same way with `sha256sum -c`.
4. On macOS, move `Knot.app` to `/Applications` before opening it. On Linux, extract the `tar.gz` and run `knot`. On Windows, extract the `zip` and run `knot.exe`. The Linux and Windows archives are unsigned and have no installer.
5. Launch Knot, create or open a workspace, then add the coding agents you want it to manage.

Each release also carries `Knot_<version>_aarch64.cdx.json`, a [CycloneDX](https://cyclonedx.org) software bill of materials that lists the Rust crates built into the app.

## macOS quarantine and signing

Release builds may be unsigned. macOS can prevent an unsigned application from making local network connections until you remove quarantine and ad-hoc sign it. After moving Knot to `/Applications`, run:

```sh
xattr -d com.apple.quarantine "/Applications/Knot.app"
codesign --force --deep --sign - "/Applications/Knot.app"
```

Run these commands only for a Knot app you downloaded from the project's release page. If Gatekeeper still blocks the app, confirm its path and repeat the commands against that path.

## Updating

Knot checks for a new release about a minute after launch and then once a day. To check yourself, choose **Knot > Check for Updates…**, or **Check Now** under **Settings > General > Updates**. Turn off **Automatically check for updates** there to stop the daily check; a check you start yourself still runs.

A new version is announced once, with a desktop notification if notifications are on. **Skip This Version** stops the announcements for that version. Security updates are always announced, can't be skipped, and list the advisories that affect your version. Every check is recorded in Knot's log.

Every update is verified before Knot offers it: the release feed is signed, and the download must match the size and SHA-256 digest the feed lists. Until a release publishes a signed feed, Knot reports that no update information is published yet.

How Knot updates depends on how you installed it:

| Installed from | How to update |
|---|---|
| Release download, macOS | Choose **Install Update**. Knot downloads and verifies the new version beside `Knot.app`, then offers **Install and Restart**. Knot quits as usual (including the warning about agents that are still working), replaces `Knot.app`, and opens the new version. |
| Homebrew | Run `brew upgrade --cask knot-ai`. The update window shows the command with a button that copies it. Knot doesn't replace a Homebrew install itself. |
| Linux or Windows archive | Choose **Download…** to open the release page, then download and extract the new archive as in [Download a release](#download-a-release). |

On macOS, Knot can only replace itself if you can write to the folder that holds `Knot.app` and to `Knot.app` itself. If you can't, it downloads nothing and offers the release page instead. If any step fails, the copy you're running stays as it was.

An in-app update doesn't add the quarantine attribute, so the [quarantine steps](#macos-quarantine-and-signing) aren't needed again. Release builds are ad-hoc signed, though, and macOS ties privacy permissions such as Local Network access to the exact build of an ad-hoc signed app. After each update macOS may ask for those permissions again. Allow them as you did the first time.

## Build from source

Source builds are supported on macOS, Ubuntu and Windows. Install the Rust version in `rust-toolchain.toml`, Git 2.30 or newer, a supported GPUI-Kit desktop environment, and at least one coding CLI such as Claude Code, Codex, Gemini CLI, GitHub Copilot, or OpenCode.

```sh
git clone https://github.com/pilgrimagesoftware/Knot-App.git
cd Knot-App
make
cargo run -p knot
```

Use `make fmt`, `make lint`, `make test`, and `make build` when developing from source.

## Agent shell notes

Knot's shell agents load your normal shell configuration. Prompt themes that start a daemon for every shell can create unnecessary background processes in agent terminals. See the [agent shells reference]({{ '/latest/reference/agent-shells/' | relative_url }}) for the shell configuration guidance.
