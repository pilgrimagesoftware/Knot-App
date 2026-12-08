//! The diagnostics lines a report carries. [`collect`] blocks - it runs
//! `sw_vers` and `uname` - so it is only called off the main thread.

use std::process::{Command, Stdio};

use postillion::ui::Diagnostic;

use crate::about_window::build_info;

/// Which binary is running and on what. Labels are localized; values are not.
pub(super) fn collect() -> Vec<Diagnostic> {
    let os = os_line(std::env::consts::OS,
                     product_version().as_deref(),
                     kernel_release().as_deref());
    [("report_issue.diagnostics.app", build_info::build_details()),
     ("report_issue.diagnostics.os", os),
     ("report_issue.diagnostics.arch", std::env::consts::ARCH.to_owned())].into_iter()
                                                                          .map(|(key, value)| {
                                                                              Diagnostic {
        label: knot_core::l10n::t(key),
        value,
    }
                                                                          })
                                                                          .collect()
}

/// `macOS 26.0 (Darwin 25.6.0)`. The product version leads because it is
/// what a user and a maintainer both call the OS; the kernel release follows
/// because it is what is left when the product version cannot be read, and
/// the line must still name something.
fn os_line(os: &str, product: Option<&str>, kernel: Option<&str>) -> String {
    let name = match os {
        "macos" => "macOS",
        other => other,
    };
    match (product, kernel) {
        (Some(product), Some(kernel)) => format!("{name} {product} ({kernel})"),
        (Some(product), None) => format!("{name} {product}"),
        (None, Some(kernel)) => format!("{name} ({kernel})"),
        (None, None) => name.to_owned(),
    }
}

/// `sw_vers -productVersion`, on macOS only.
fn product_version() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    read_command("/usr/bin/sw_vers", &["-productVersion"])
}

/// `uname -sr`: the kernel's name and release, e.g. `Darwin 25.6.0`.
fn kernel_release() -> Option<String> {
    read_command("/usr/bin/uname", &["-sr"])
}

/// A command's trimmed stdout, or `None` when it could not run, failed, or
/// said nothing. Absolute paths: a Finder-launched app's `PATH` is not to be
/// relied on, and both tools live in `/usr/bin` on every host that has them.
fn read_command(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args)
                                      .stdin(Stdio::null())
                                      .stderr(Stdio::null())
                                      .output()
                                      .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (output.status.success() && !text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_os_line_names_product_and_kernel() {
        assert_eq!(os_line("macos", Some("26.0"), Some("Darwin 25.6.0")),
                   "macOS 26.0 (Darwin 25.6.0)");
    }

    #[test]
    fn the_os_line_falls_back_to_the_kernel() {
        assert_eq!(os_line("macos", None, Some("Darwin 25.6.0")),
                   "macOS (Darwin 25.6.0)");
        assert_eq!(os_line("macos", None, None), "macOS");
        assert_eq!(os_line("linux", None, Some("Linux 6.8.0")),
                   "linux (Linux 6.8.0)");
    }

    #[test]
    fn a_command_that_cannot_run_reads_as_none() {
        assert_eq!(read_command("/nonexistent/knot-test-binary", &[]), None);
    }
}
