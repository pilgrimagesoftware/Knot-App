//! One run of `make-feed`: read the inputs a [`Command`] names, build, write.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use time::OffsetDateTime;

use super::args::{self, Command, PreviousFiles};
use super::{MakeFeedError, Previous, Release, build};
use crate::feed::SignedFeed;
use crate::keys::TrustedKeys;

/// Parses `args` (without the program name), builds the manifest with the
/// previous one verified against `keys`, and writes it to `--out`.
///
/// # Errors
///
/// Any [`MakeFeedError`]; nothing is written unless the manifest built.
pub fn run(args: impl IntoIterator<Item = OsString>, keys: &TrustedKeys)
           -> Result<(), MakeFeedError> {
    let command = args::parse(args)?;
    let json = build(&release(&command)?, keys)?;
    fs::write(&command.out, json).map_err(|source| MakeFeedError::Write { path: command.out
                                                                                       .clone(),
                                                                          source })
}

fn release(command: &Command) -> Result<Release, MakeFeedError> {
    let previous = match &command.previous {
        PreviousFiles::FirstRelease => Previous::FirstRelease,
        PreviousFiles::Signed { manifest, signature } => {
            Previous::Signed(SignedFeed { manifest:  fs::read(manifest).map_err(read(manifest))?,
                                          signature: fs::read_to_string(signature).map_err(read(signature))?, })
        }
    };
    let pub_date = command.pub_date.unwrap_or_else(|| {
                                       let now = OffsetDateTime::now_utc();
                                       // Whole seconds: nothing reads finer.
                                       now.replace_nanosecond(0).unwrap_or(now)
                                   });
    Ok(Release { version: command.version.clone(),
                 notes_url: command.notes_url.clone(),
                 pub_date,
                 previous,
                 advisories: command.advisories.clone(),
                 artifacts: command.artifacts.clone() })
}

fn read(path: &Path) -> impl FnOnce(std::io::Error) -> MakeFeedError + '_ {
    move |source| MakeFeedError::Read { path: path.to_owned(),
                                        source }
}
