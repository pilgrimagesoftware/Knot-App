# Spec Delta

## Purpose

Tells the user when a newer Knot release exists and, where Knot can do it safely, installs it. Only
releases whose signed manifest and artifact verify are accepted, and a security fix is never easy to miss.

## ADDED Requirements

### Requirement: Knot checks for a newer release on a schedule

While "Automatically check for updates" is on, Knot SHALL check the release feed shortly after launch
and then once a day while it runs, without the user asking. A check that fails SHALL be retried at
the next interval and SHALL NOT stop later checks. While the setting is off, Knot SHALL make no
request to the feed except when the user asks for a check.

Divergence from the Swift reference: none. This is Sparkle's default schedule.

#### Scenario: Check after launch

- **GIVEN** automatic checks are on
- **WHEN** Knot has been running for the first-check delay
- **THEN** it requests the release feed once

#### Scenario: Failed check retries next interval

- **GIVEN** automatic checks are on and the feed is unreachable
- **WHEN** a scheduled check fails
- **THEN** Knot logs the failure, shows nothing to the user, and checks again at the next interval

#### Scenario: Automatic checks off

- **GIVEN** automatic checks are off
- **WHEN** Knot runs for longer than the check interval
- **THEN** it makes no request to the release feed

### Requirement: The user can check for updates on demand

Choosing Check for Updates… or Settings' Check Now SHALL run a check now, whatever the automatic-check setting. While a
check, download or install is in progress, the item SHALL be disabled. Unlike a scheduled check, a
check the user asked for SHALL always report its result: a newer release, "Knot is up to date"
naming the running version, or the reason the check failed.

#### Scenario: Up to date

- **GIVEN** the feed's newest release is the running version
- **WHEN** the user chooses Check for Updates…
- **THEN** Knot says it is up to date and names the running version

#### Scenario: Check fails on demand

- **GIVEN** the feed is unreachable
- **WHEN** the user chooses Check for Updates…
- **THEN** Knot shows that the check failed and why

#### Scenario: No feed published yet

- **GIVEN** the latest release has no `latest.json`
- **WHEN** the user chooses Check for Updates…
- **THEN** Knot says no update information is published yet, shows no error, and the log records it at info level

#### Scenario: Result shows the feed's date

- **WHEN** an on-demand check gets a verified manifest
- **THEN** the result shows the manifest's publication date

#### Scenario: Item disabled during a check

- **WHEN** a check is in progress
- **THEN** Check for Updates… is disabled until it finishes

### Requirement: Only a verified manifest is trusted

Knot SHALL accept a release manifest only when its detached signature verifies against one of the
public keys built into the running binary. A manifest that fails verification, can't be parsed, or
names no artifact for the running platform SHALL be treated as a failed check. Its content SHALL NOT
be shown to the user or acted on.

#### Scenario: Tampered manifest

- **GIVEN** the feed serves a manifest whose bytes differ from what was signed
- **WHEN** Knot checks for updates
- **THEN** the check fails with a signature error and no update is offered

#### Scenario: Unknown signing key

- **GIVEN** the manifest is validly signed by a key not built into Knot
- **WHEN** Knot checks for updates
- **THEN** the check fails with a signature error and no update is offered

### Requirement: A stale feed is logged

When a verified manifest's publication date is more than 60 days old, Knot SHALL log a warning naming
the date, because a feed can be frozen on an old release without breaking its signature.

#### Scenario: Old feed

- **GIVEN** the verified manifest was published 90 days ago
- **WHEN** a check runs
- **THEN** the log records a stale-feed warning with the publication date

### Requirement: Only a newer version is offered

Knot SHALL offer an update only when the verified manifest's version is strictly newer than the
running version under semantic-version ordering. An equal or older version SHALL mean "up to date",
so a replayed old manifest can't downgrade Knot.

#### Scenario: Replayed old manifest

- **GIVEN** the feed serves a validly signed manifest for an older release
- **WHEN** Knot checks for updates
- **THEN** no update is offered

#### Scenario: Prerelease ordering

- **GIVEN** the running version is 1.47.0-rc.1 and the manifest's version is 1.47.0
- **WHEN** Knot checks for updates
- **THEN** 1.47.0 is offered

### Requirement: A found update is announced once

When a check first finds a given newer version, Knot SHALL raise one desktop notification for it if
desktop notifications are enabled. Until the update is installed or skipped, the update SHALL stay
reachable from Check for Updates…. Later checks that find the same version SHALL NOT notify again.

#### Scenario: Same version found twice

- **GIVEN** a scheduled check already announced 1.47.0
- **WHEN** the next day's check finds 1.47.0 again
- **THEN** no second notification is raised

### Requirement: The update window offers install, later or skip

An offered update SHALL be presented in a window showing the running and offered versions, a link to the
release notes, and three choices: install, Remind Me Later, and Skip This Version. Remind Me Later
SHALL close the window. Skip This Version SHALL stop automatic announcements of that version.

#### Scenario: Skip a version

- **GIVEN** the user chose Skip This Version for 1.47.0
- **WHEN** a scheduled check finds 1.47.0
- **THEN** nothing is announced

#### Scenario: Skipped version still reachable on demand

- **GIVEN** the user skipped 1.47.0
- **WHEN** the user chooses Check for Updates…
- **THEN** the update window offers 1.47.0

#### Scenario: Skip survives a restart

- **GIVEN** the user skipped 1.47.0 and quit Knot
- **WHEN** Knot starts and a scheduled check finds 1.47.0
- **THEN** nothing is announced

#### Scenario: A newer version than the skipped one

- **GIVEN** the user skipped 1.47.0
- **WHEN** a scheduled check finds 1.47.1
- **THEN** 1.47.1 is announced

### Requirement: Security updates are flagged and can't be skipped

An offered update SHALL be a security update when the running version is older than the first fixed
version of any advisory the verified manifest lists. The update window and the notification SHALL say
so, and the window SHALL list those advisories' identifiers. A security update SHALL be announced even
when its version was skipped, and the window SHALL NOT offer Skip This Version for it.

#### Scenario: Security update labelled

- **GIVEN** the manifest for 1.47.1 lists one advisory fixed in 1.47.1, and Knot 1.47.0 is running
- **WHEN** Knot offers 1.47.1
- **THEN** the window and the notification label it a security update and the window names the advisory

#### Scenario: Fix shipped in an earlier release than the offer

- **GIVEN** Knot 1.45.0 is running, and the latest manifest is 1.48.0 listing an advisory fixed in 1.47.1
- **WHEN** Knot offers 1.48.0
- **THEN** it's labelled a security update naming that advisory, with no Skip This Version choice

#### Scenario: Already fixed

- **GIVEN** Knot 1.47.1 is running, and the 1.48.0 manifest lists only an advisory fixed in 1.47.1
- **WHEN** Knot offers 1.48.0
- **THEN** it's an ordinary update and can be skipped

#### Scenario: Skip doesn't hide a security update

- **GIVEN** the user skipped 1.48.0 when it listed no advisories, and a re-signed manifest now lists one fixed in 1.48.0
- **WHEN** a scheduled check runs
- **THEN** 1.48.0 is announced as a security update with no Skip This Version choice

### Requirement: Manifest links are checked

An advisory identifier that doesn't match the GHSA format SHALL be ignored and logged, never shown. A
release notes URL outside the repository's releases pages SHALL be replaced by the release page URL
built from the version.

#### Scenario: Malformed advisory identifier

- **GIVEN** a verified manifest listing an advisory with identifier `javascript:alert(1)`
- **WHEN** Knot offers the update
- **THEN** that advisory isn't shown and the log records it

### Requirement: The downloaded artifact must match the signed manifest

Before installing, Knot SHALL check that the downloaded artifact's size and SHA-256 digest equal
the values the verified manifest gives for the running platform. On a mismatch, Knot SHALL delete the
download, install nothing, and report the failure. Every request, including each redirect hop, SHALL use
HTTPS, and Knot SHALL follow at most 5 redirects.

#### Scenario: Corrupted download

- **GIVEN** the downloaded archive's digest differs from the manifest's
- **WHEN** Knot verifies it
- **THEN** the file is deleted, nothing is installed, and the window shows a verification error

### Requirement: Install on macOS needs confirmation and restarts Knot

On macOS, for a copy not installed by Homebrew, choosing install SHALL download and verify the
update, then ask before restarting. On confirmation Knot SHALL quit through its normal quit path,
replace its app bundle with the verified one, and start the new version. Knot SHALL never install
without that confirmation.

#### Scenario: Confirmed install

- **GIVEN** an update was downloaded and verified
- **WHEN** the user confirms Install and Restart
- **THEN** Knot quits as it normally does, the app bundle at the same path is the new version, and the new version starts

#### Scenario: Quit warning still applies

- **GIVEN** agents are running and the quit warning is on
- **WHEN** the user confirms Install and Restart
- **THEN** the quit warning is shown first, and cancelling it cancels the install, leaving the running copy untouched

### Requirement: A failed install leaves the running copy intact

If any install step fails (the bundle's folder isn't writable, the replacement bundle doesn't pass the
platform's code-signature check, its identifier or version doesn't match the manifest, or the bundle
can't be replaced), Knot
SHALL leave the installed copy exactly as it was, report the failure, and keep running.

#### Scenario: Bundle can't be replaced

- **GIVEN** the user can't write to the folder holding Knot.app
- **WHEN** the user chooses install
- **THEN** Knot doesn't download, explains that it can't replace itself there, and offers to open the release page

#### Scenario: Bundle identifier mismatch

- **GIVEN** a verified archive whose app bundle has a different bundle identifier
- **WHEN** Knot prepares the install
- **THEN** the install is refused and the installed copy is unchanged

### Requirement: A signed install only accepts the same team

When the running bundle is signed with a Team ID, Knot SHALL accept a replacement bundle only if it is
signed with the same Team ID. An ad-hoc signed running bundle imposes no Team ID check.

#### Scenario: Team-signed copy offered an ad-hoc bundle

- **GIVEN** the running bundle has a Team ID and the verified archive's bundle is ad-hoc signed
- **WHEN** Knot prepares the install
- **THEN** the install is refused, the failure is reported, and the installed copy is unchanged

### Requirement: The staged bundle can't be swapped after verification

Knot SHALL create its staging folder fresh, readable only by the user, and SHALL refuse an existing
path or a symlink there. The process that replaces the bundle SHALL accept only a staging folder beside
the running bundle and SHALL repeat the identifier, version and code-signature checks immediately
before replacing it.

#### Scenario: Planted staging folder

- **GIVEN** a folder or symlink already exists at the staging path
- **WHEN** Knot starts a download
- **THEN** it refuses, reports the failure, and doesn't write into or follow it

#### Scenario: Bundle changed after verification

- **GIVEN** a verified, staged bundle that is modified before the user confirms Install and Restart
- **WHEN** the swap runs
- **THEN** the re-check fails, nothing is renamed, and the running copy stays installed

#### Scenario: Helper given a foreign path

- **WHEN** the replace helper is invoked with a staging path outside the running bundle's folder
- **THEN** it refuses and changes nothing

### Requirement: Homebrew installs are pointed to brew

When the running copy was installed by the Homebrew cask, Knot SHALL check and announce updates as
usual. Instead of installing, the update window SHALL show the fixed command `brew upgrade --cask knot-ai`
with a control that copies it, and a link to the release page. Knot SHALL NOT replace a
Homebrew-installed bundle itself.

#### Scenario: Cask install

- **GIVEN** Knot was installed with `brew install --cask knot-ai`
- **WHEN** an update is offered
- **THEN** the window shows `brew upgrade --cask knot-ai` with a copy control, and no install button

### Requirement: Linux and Windows open the release page

On Linux and Windows, the update window's install choice SHALL open the release's page in the user's
default browser. Knot SHALL NOT replace its own binary on those platforms.

#### Scenario: Linux update

- **GIVEN** Knot runs on Linux and an update is offered
- **WHEN** the user chooses the window's download choice
- **THEN** the release page opens in the default browser and the running binary is unchanged

### Requirement: Update activity is logged

Knot SHALL write to the application log each check with its result (version found, up to date, or the
failure reason), each signature or digest verification failure, and each install attempt with its
outcome.

#### Scenario: Signature failure logged

- **WHEN** a manifest fails signature verification
- **THEN** the application log records the failure with the feed URL and the reason

### Requirement: Update text is localized

Every piece of user-facing text in the update window, the notification, the menu item and the
Settings Updates section SHALL come from the localization catalog.

#### Scenario: Keys resolve

- **WHEN** the update window is shown in any state
- **THEN** every string it shows resolves through the localization catalog
