# Spec Delta

## MODIFIED Requirements

### Requirement: The window credits what the app is built from

The About window SHALL show a credits area naming:

- The app's author.
- The license the app itself is distributed under.
- The third-party work embedded in the binary that carries an attribution
  obligation - by name and license - specifically the bundled fonts, the UI
  toolkit, and the terminal engine.
- The work this app was derived from, by name and author. The Rust app is
  its own work under its own copyright, and says so; the Swift app it was
  ported from is someone else's, and saying so is owed to them.

The credits area SHALL NOT reproduce full license texts; naming the work and
its license is what is required here. No "Check for Updates" control SHALL
appear in this window: checking for updates lives in the application menu and
the Settings window's Updates section, per `app-updates`, as it did in the
Swift reference.

#### Scenario: Attribution is present

- **WHEN** the user opens the About window
- **THEN** the credits area names the author, the app's license, each
  embedded third-party work with its license, and the app this one was
  derived from

#### Scenario: No update control

- **WHEN** the user opens the About window
- **THEN** it offers no control to check for or install updates
