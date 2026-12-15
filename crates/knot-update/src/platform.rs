//! The manifest's platform key for the running build.

use crate::consts::{PLATFORM_DARWIN_AARCH64, PLATFORM_LINUX_X86_64, PLATFORM_WINDOWS_X86_64};

/// The `platforms` key whose artifact this build installs or announces, or
/// `None` on a target releases don't build for.
#[must_use]
pub const fn current() -> Option<&'static str> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some(PLATFORM_DARWIN_AARCH64)
    }
    else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some(PLATFORM_LINUX_X86_64)
    }
    else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some(PLATFORM_WINDOWS_X86_64)
    }
    else {
        None
    }
}
