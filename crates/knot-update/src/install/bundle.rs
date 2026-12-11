//! Checks an unpacked bundle before it may replace the running one (D6
//! step 4), and again in the replace helper right before the swap.
//!
//! Identifier and version come from `Contents/Info.plist`. The signature
//! is checked with `/usr/bin/codesign --verify --deep --strict`, which runs
//! a process: call these off the main thread. When the running bundle has a
//! Team ID, the new one must carry the same one, so an ad-hoc bundle can't
//! replace a Developer ID copy (spec: "A signed install only accepts the
//! same team").

use std::path::Path;
use std::process::Command;

use semver::Version;

use crate::consts::CODESIGN;
use crate::error::{Result, UpdateError};

/// What a replacement bundle must be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub identifier: String,
    pub version:    Version,
    /// The running bundle's Team ID; `None` for an ad-hoc copy, which
    /// imposes no Team ID check.
    pub team_id:    Option<String>,
}

impl Expected {
    /// The running bundle's identifier and Team ID, with the version the
    /// manifest promised.
    ///
    /// # Errors
    ///
    /// [`UpdateError::BundleMismatch`] if the running bundle's Info.plist
    /// can't be read; [`UpdateError::Io`] if `codesign` can't run.
    pub fn for_update(running: &Path, version: Version) -> Result<Self> {
        let identifier = info(running)?.identifier;
        let team_id = team_id(running)?;
        Ok(Self { identifier,
                  version,
                  team_id })
    }
}

/// Refuses `bundle` unless it matches `expected` and its signature verifies.
///
/// # Errors
///
/// [`UpdateError::BundleMismatch`] for a different identifier or version, or
/// an unreadable Info.plist; [`UpdateError::CodeSignature`] for a signature
/// that doesn't verify or a Team ID that doesn't match; [`UpdateError::Io`]
/// if `codesign` can't run.
pub fn check(bundle: &Path, expected: &Expected) -> Result<()> {
    let info = info(bundle)?;
    if info.identifier != expected.identifier {
        return Err(UpdateError::BundleMismatch(format!("bundle identifier {} is not {}",
                                                       info.identifier, expected.identifier)));
    }
    if Version::parse(&info.version).ok().as_ref() != Some(&expected.version) {
        return Err(UpdateError::BundleMismatch(format!("version {} is not {}",
                                                       info.version,
                                                       expected.version)));
    }
    let verify = Command::new(CODESIGN).args(["--verify", "--deep", "--strict"])
                                       .arg(bundle)
                                       .output()?;
    if !verify.status.success() {
        let reason = String::from_utf8_lossy(&verify.stderr);
        return Err(UpdateError::CodeSignature(reason.trim().to_owned()));
    }
    if let Some(team) = &expected.team_id {
        let found = team_id(bundle)?;
        if found.as_ref() != Some(team) {
            let found = found.as_deref().unwrap_or("none (ad-hoc)");
            return Err(UpdateError::CodeSignature(format!("Team ID {found} is not {team}")));
        }
    }
    Ok(())
}

struct Info {
    identifier: String,
    version:    String,
}

fn info(bundle: &Path) -> Result<Info> {
    let path = bundle.join("Contents/Info.plist");
    let unreadable = || UpdateError::BundleMismatch(format!("{} is unreadable", path.display()));
    let plist = plist::Value::from_file(&path).map_err(|_| unreadable())?;
    let dict = plist.as_dictionary().ok_or_else(unreadable)?;
    let field = |key: &str| {
        dict.get(key)
            .and_then(plist::Value::as_string)
            .map(str::to_owned)
            .ok_or_else(|| UpdateError::BundleMismatch(format!("Info.plist has no {key}")))
    };
    Ok(Info { identifier: field("CFBundleIdentifier")?,
              version:    field("CFBundleShortVersionString")?, })
}

/// The bundle's Team ID, or `None` if it's ad-hoc signed or unsigned.
///
/// # Errors
///
/// [`UpdateError::Io`] if `codesign` can't run.
pub fn team_id(bundle: &Path) -> Result<Option<String>> {
    let output = Command::new(CODESIGN).args(["-d", "--verbose=2"])
                                       .arg(bundle)
                                       .output()?;
    // `codesign -d` reports on stderr. An unsigned bundle fails, and has no
    // Team ID either.
    let report = String::from_utf8_lossy(&output.stderr);
    Ok(report.lines()
             .find_map(|line| line.strip_prefix("TeamIdentifier="))
             .map(str::trim)
             .filter(|team| !team.is_empty() && *team != "not set")
             .map(str::to_owned))
}

#[cfg(test)]
mod tests;
