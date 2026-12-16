//! `make-feed`'s command line, parsed into typed values at the boundary:
//! versions, advisory IDs and dates are checked here, not where they're
//! used.

use std::ffi::OsString;
use std::path::PathBuf;

use semver::Version;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{ArtifactFile, MakeFeedError};
use crate::manifest::{Advisory, AdvisoryId};

pub(super) const USAGE: &str = "usage: make-feed --version <x.y.z> --out <latest.json> \
                         (--previous <latest.json> --previous-signature <latest.json.minisig> \
                         | --first-release) --artifact <platform>=<file>... \
                         [--advisory <GHSA-xxxx-xxxx-xxxx>=<fixed-in>...] [--notes-url <url>] \
                         [--pub-date <rfc3339>]";

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Command {
    pub(super) version:    Version,
    pub(super) notes_url:  Option<String>,
    /// Now, to the second, when `None`.
    pub(super) pub_date:   Option<OffsetDateTime>,
    pub(super) previous:   PreviousFiles,
    pub(super) advisories: Vec<Advisory>,
    pub(super) artifacts:  Vec<ArtifactFile>,
    pub(super) out:        PathBuf,
}

/// Where the previous manifest is, or that there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PreviousFiles {
    FirstRelease,
    Signed {
        manifest:  PathBuf,
        signature: PathBuf,
    },
}

/// The options as given, before the cross-option checks.
#[derive(Default)]
struct Given {
    version:            Option<Version>,
    notes_url:          Option<String>,
    pub_date:           Option<OffsetDateTime>,
    previous:           Option<PathBuf>,
    previous_signature: Option<PathBuf>,
    first_release:      bool,
    advisories:         Vec<Advisory>,
    artifacts:          Vec<ArtifactFile>,
    out:                Option<PathBuf>,
}

/// Parses the arguments after the program name.
///
/// # Errors
///
/// [`MakeFeedError::Usage`] for an unknown, repeated, missing or malformed
/// option, or for both or neither of `--previous` and `--first-release`.
pub(super) fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, MakeFeedError> {
    let mut given = Given::default();
    let mut args = args.into_iter();
    while let Some(flag) = args.next() {
        let flag = text(flag)?;
        if flag == "--first-release" {
            given.first_release = true;
            continue;
        }
        let value = text(args.next()
                             .ok_or_else(|| usage(&format!("{flag} needs a value")))?)?;
        match flag.as_str() {
            "--version" => set(&mut given.version, &flag, parse_version(&value)?)?,
            "--notes-url" => set(&mut given.notes_url, &flag, value)?,
            "--pub-date" => set(&mut given.pub_date, &flag, parse_date(&value)?)?,
            "--previous" => set(&mut given.previous, &flag, PathBuf::from(value))?,
            "--previous-signature" => {
                set(&mut given.previous_signature, &flag, PathBuf::from(value))?;
            }
            "--advisory" => given.advisories.push(parse_advisory(&value)?),
            "--artifact" => given.artifacts.push(parse_artifact(&value)?),
            "--out" => set(&mut given.out, &flag, PathBuf::from(value))?,
            _ => return Err(usage(&format!("unknown option {flag}"))),
        }
    }
    let previous = match (given.previous, given.previous_signature, given.first_release) {
        (Some(manifest), Some(signature), false) => PreviousFiles::Signed { manifest,
                                                                            signature },
        (None, None, true) => PreviousFiles::FirstRelease,
        (None, None, false) => {
            return Err(usage("give --previous and --previous-signature, or --first-release"));
        }
        _ => {
            return Err(usage("--previous needs --previous-signature, and neither goes with \
                              --first-release"));
        }
    };
    Ok(Command { version: given.version
                               .ok_or_else(|| usage("--version is required"))?,
                 notes_url: given.notes_url,
                 pub_date: given.pub_date,
                 previous,
                 advisories: given.advisories,
                 artifacts: given.artifacts,
                 out: given.out.ok_or_else(|| usage("--out is required"))? })
}

fn usage(problem: &str) -> MakeFeedError {
    MakeFeedError::Usage(format!("{problem}\n{USAGE}"))
}

fn text(arg: OsString) -> Result<String, MakeFeedError> {
    arg.into_string()
       .map_err(|arg| usage(&format!("argument {} is not UTF-8", arg.display())))
}

fn set<T>(slot: &mut Option<T>, flag: &str, value: T) -> Result<(), MakeFeedError> {
    if slot.replace(value).is_some() {
        return Err(usage(&format!("{flag} given twice")));
    }
    Ok(())
}

fn parse_version(value: &str) -> Result<Version, MakeFeedError> {
    Version::parse(value).map_err(|error| usage(&format!("version {value:?}: {error}")))
}

fn parse_date(value: &str) -> Result<OffsetDateTime, MakeFeedError> {
    OffsetDateTime::parse(value, &Rfc3339).map_err(|error| {
                                              usage(&format!("--pub-date {value:?}: {error}"))
                                          })
}

/// `GHSA-xxxx-xxxx-xxxx=1.47.1`.
fn parse_advisory(value: &str) -> Result<Advisory, MakeFeedError> {
    let (id, fixed_in) =
        value.split_once('=').ok_or_else(|| {
                                  usage(&format!("--advisory {value:?}: expected \
                                                             <id>=<fixed-in>"))
                              })?;
    let id =
        AdvisoryId::parse(id).ok_or_else(|| usage(&format!("--advisory {id:?} is not a GHSA ID")))?;
    Ok(Advisory { id,
                  fixed_in: parse_version(fixed_in)? })
}

/// `darwin-aarch64=dist/Knot_1.48.0_aarch64.app.tar.gz`.
fn parse_artifact(value: &str) -> Result<ArtifactFile, MakeFeedError> {
    match value.split_once('=') {
        Some((platform, path)) if !platform.is_empty() && !path.is_empty() => {
            Ok(ArtifactFile { platform: platform.to_owned(),
                              path:     PathBuf::from(path), })
        }
        _ => Err(usage(&format!("--artifact {value:?}: expected <platform>=<file>"))),
    }
}
