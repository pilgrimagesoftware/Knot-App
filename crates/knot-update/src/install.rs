//! The macOS install (design D6): stage beside the running bundle, unpack,
//! check the bundle, and hand off to the replace helper.
//!
//! Staging and unpacking are plain Unix and are tested on every Unix CI
//! runner; the bundle checks and the helper need `codesign` and exist on
//! macOS only. Linux and Windows only announce updates (D8).

#[cfg(target_os = "macos")]
pub mod bundle;
#[cfg(target_os = "macos")]
pub mod finish;
#[cfg(target_os = "macos")]
pub mod prepare;
pub mod report;
#[cfg(target_os = "macos")]
mod signed;
pub mod staging;
pub mod unpack;

#[cfg(test)]
#[cfg(target_os = "macos")]
mod test_bundle;

#[cfg(target_os = "macos")]
pub use bundle::{Expected, check};
#[cfg(target_os = "macos")]
pub use finish::{FinishArgs, finish};
#[cfg(target_os = "macos")]
pub use prepare::{Prepared, prepare};
pub use report::{Report, UnreadableReport};
pub use staging::{Staging, remove_leftovers};
pub use unpack::unpack;
