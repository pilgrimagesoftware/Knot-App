//! A server started as a process and spoken to over its pipes, one JSON
//! message per line.
//!
//! The process is started in a group of its own and the whole group is
//! stopped afterwards. `npx` and `uvx` start the real server as a child of
//! their own, and stopping only the launcher would leave that child running
//! and holding the pipe this side reads.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Instant;

use serde_json::Value;

use crate::consts::MAX_LINE_BYTES;
use crate::endpoint::StdioServer;
use crate::error::{ClientError, Result};
use crate::session::{Exchange, answers};

pub(crate) struct StdioExchange {
    child:    Child,
    stdin:    ChildStdin,
    /// Lines read off the server's stdout by a thread of their own, so a
    /// read can be bounded by the deadline.
    lines:    Receiver<String>,
    deadline: Instant,
}

impl StdioExchange {
    /// Starts `server` with `path` as its `PATH`, stderr discarded.
    pub(crate) fn spawn(server: &StdioServer, path: &str, deadline: Instant) -> Result<Self> {
        let mut command = Command::new(&server.program);
        command.args(&server.args)
               .env("PATH", path)
               .envs(server.env.iter().map(|(name, value)| (name, value)))
               .stdin(Stdio::piped())
               .stdout(Stdio::piped())
               .stderr(Stdio::null());
        if let Some(cwd) = &server.cwd {
            command.current_dir(cwd);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let mut child =
            command.spawn()
                   .map_err(|source| ClientError::Spawn { program: server.program.clone(),
                                                          source })?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take())
        else {
            stop(&mut child);
            return Err(ClientError::Closed);
        };
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            // An over-long line is skipped; the error or end of the pipe ends
            // the thread, which `request` reads as the server closing.
            while let Ok(Some(line)) = read_line(&mut reader, MAX_LINE_BYTES) {
                if let Line::Text(line) = line
                   && sender.send(line).is_err()
                {
                    break;
                }
            }
        });
        Ok(Self { child,
                  stdin,
                  lines,
                  deadline })
    }

    fn write(&mut self, message: &Value) -> Result<()> {
        let mut line = message.to_string();
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|()| self.stdin.flush())
            .map_err(|_| ClientError::Closed)
    }
}

impl Exchange for StdioExchange {
    fn request(&mut self, id: u64, message: &Value) -> Result<Value> {
        self.write(message)?;
        loop {
            let left = self.deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    // Anything that is not JSON - a banner a server printed
                    // to stdout by mistake - is skipped, not fatal.
                    if let Ok(message) = serde_json::from_str::<Value>(&line)
                       && answers(&message, id)
                    {
                        return Ok(message);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(ClientError::TimedOut);
                }
                Err(RecvTimeoutError::Disconnected) => return Err(ClientError::Closed),
            }
        }
    }

    fn notify(&mut self, message: &Value) -> Result<()> {
        self.write(message)
    }
}

impl Drop for StdioExchange {
    fn drop(&mut self) {
        stop(&mut self.child);
    }
}

/// One line read by [`read_line`].
#[derive(Debug, PartialEq, Eq)]
enum Line {
    Text(String),
    /// Longer than the limit: read past and dropped.
    TooLong,
}

/// The next line of `reader`, holding at most `max` bytes of it: a longer one
/// is read past in `max`-sized pieces and reported as [`Line::TooLong`].
/// `None` at the end of the pipe.
fn read_line(reader: &mut impl BufRead, max: usize) -> std::io::Result<Option<Line>> {
    let mut buffer = Vec::new();
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    if reader.by_ref().take(limit).read_until(b'\n', &mut buffer)? == 0 {
        return Ok(None);
    }
    if buffer.last() == Some(&b'\n') {
        buffer.pop();
        return Ok(Some(Line::Text(String::from_utf8_lossy(&buffer).into_owned())));
    }
    if buffer.len() <= max {
        // The last line, with no newline after it.
        return Ok(Some(Line::Text(String::from_utf8_lossy(&buffer).into_owned())));
    }
    // Over the limit: read on to its end without keeping it.
    loop {
        buffer.clear();
        let read = reader.by_ref().take(limit).read_until(b'\n', &mut buffer)?;
        if read == 0 || buffer.last() == Some(&b'\n') {
            return Ok(Some(Line::TooLong));
        }
    }
}

/// Stops the server and everything it started, and reaps it.
fn stop(child: &mut Child) {
    #[cfg(unix)]
    knot_processes::shell::signal_group(child.id(), knot_processes::shell::Signal::Kill);
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::{Line, read_line};

    fn lines(input: &str, max: usize) -> Vec<Line> {
        let mut reader = Cursor::new(input.as_bytes().to_vec());
        let mut out = Vec::new();
        while let Some(line) = read_line(&mut reader, max).expect("reads") {
            out.push(line);
        }
        out
    }

    /// A line over the limit is skipped and the lines after it still read.
    #[test]
    fn an_over_long_line_is_skipped_and_reading_goes_on() {
        let long = "x".repeat(100);
        let input = format!("first\n{long}\nsecond\nlast");

        assert_eq!(lines(&input, 8),
                   [Line::Text("first".to_owned()),
                    Line::TooLong,
                    Line::Text("second".to_owned()),
                    Line::Text("last".to_owned())]);
    }

    /// A line exactly at the limit is kept.
    #[test]
    fn a_line_at_the_limit_is_kept() {
        assert_eq!(lines("12345678\n", 8), [Line::Text("12345678".to_owned())]);
    }
}
