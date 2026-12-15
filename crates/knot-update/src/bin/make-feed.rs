//! Builds a release's `latest.json`. Run by the release workflow's
//! `feed-manifest` job (tasks.md 2.4); see `knot_update::make_feed`.
//!
//! The previous manifest is verified against the keys built into this
//! crate, the same ones Knot trusts.

use std::fmt;

use knot_update::TrustedKeys;
use knot_update::make_feed::{self, MakeFeedError};

fn main() -> Result<(), Report> {
    let keys = TrustedKeys::builtin().map_err(MakeFeedError::Keys)?;
    make_feed::run(std::env::args_os().skip(1), &keys)?;
    Ok(())
}

/// Shows the error's message (exit status 1), not its `Debug` form, when `main`
/// returns it.
struct Report(MakeFeedError);

impl From<MakeFeedError> for Report {
    fn from(error: MakeFeedError) -> Self {
        Self(error)
    }
}

impl fmt::Debug for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
