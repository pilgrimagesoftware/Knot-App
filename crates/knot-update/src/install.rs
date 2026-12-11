//! The macOS install (design D6): stage beside the running bundle, unpack,
//! check the bundle, and hand off to the replace helper.
//!
//! Staging and unpacking are plain Unix and are tested on every Unix CI
//! runner; the bundle checks and the helper need `codesign` and exist on
//! macOS only. Linux and Windows only announce updates (D8).

pub mod staging;
pub mod unpack;

pub use staging::Staging;
pub use unpack::unpack;
