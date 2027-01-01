//! Writing the fake tools that tests run.
//!
//! Linux refuses to run a file that any process holds open for writing
//! (`ETXTBSY`). A child forked by a parallel test inherits this process's
//! descriptors until it execs, so a script written here could still be "busy"
//! after it was closed. A child process does the writing instead: this
//! process never holds a descriptor another test could inherit.

use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

/// Writes `body` to `path` and makes it executable.
///
/// # Errors
///
/// If `/bin/sh` can't be started, or it can't write or `chmod` `path`.
///
/// ```no_run
/// # let dir = std::path::Path::new("/tmp");
/// knot_core::test_script::write_script(&dir.join("gh"), "#!/bin/sh\nexit 0\n")?;
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn write_script(path: &Path, body: &str) -> io::Result<()> {
    let mut writer = Command::new("/bin/sh").args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
                                            .arg(path)
                                            .stdin(Stdio::piped())
                                            .spawn()?;
    // The handle is dropped at the end of the statement, so `cat` sees EOF.
    writer.stdin
          .take()
          .ok_or_else(|| io::Error::other("no stdin pipe"))?
          .write_all(body.as_bytes())?;
    let status = writer.wait()?;
    if status.success() {
        Ok(())
    }
    else {
        Err(io::Error::other(format!("writing {}: {status}", path.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_script_runs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("tool");

        write_script(&path, "#!/bin/sh\nexit 7\n").expect("write");

        let status = Command::new(&path).status().expect("run");
        assert_eq!(status.code(), Some(7));
    }

    /// The failure [`write_script`] avoids. macOS runs such a script, so
    /// this holds on Linux only.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_script_held_open_for_writing_cannot_run() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("tool");
        write_script(&path, "#!/bin/sh\n").expect("write");
        let _writer = std::fs::OpenOptions::new().append(true)
                                                 .open(&path)
                                                 .expect("open");

        let error = Command::new(&path).status().expect_err("busy");

        assert_eq!(error.kind(), io::ErrorKind::ExecutableFileBusy);
    }
}
