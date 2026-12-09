use std::io::Write;

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::*;

/// Runs `writes` through a real pipe into the stamping loop and returns
/// what reached the log, with how many flush markers were passed.
fn through_pipe(writes: &[&[u8]]) -> (String, u64) {
    let (reader, mut writer) = std::io::pipe().expect("pipe");
    let drained = Drained::default();
    let mut log = Vec::new();
    std::thread::scope(|scope| {
        let copier = scope.spawn(|| copy_stamped(reader, &mut log, &drained));
        for bytes in writes {
            writer.write_all(bytes).expect("write");
        }
        drop(writer);
        copier.join().expect("copier");
    });
    (String::from_utf8(log).expect("utf-8"), drained.seen())
}

/// Splits one log line into its time and the text logged.
fn parts(line: &str) -> (OffsetDateTime, &str) {
    let (time, text) = line.split_once(' ').expect("a time, then the line");
    (OffsetDateTime::parse(time, &Rfc3339).expect("an RFC 3339 time"), text)
}

#[test]
fn every_line_is_written_behind_a_utc_time() {
    let (log, _) = through_pipe(&[b"first\nsecond\n"]);

    let lines: Vec<_> = log.lines().map(parts).collect();
    assert_eq!(lines.iter().map(|(_, text)| *text).collect::<Vec<_>>(),
               ["first", "second"]);
    for (time, _) in lines {
        assert!(time.offset().is_utc());
    }
}

#[test]
fn a_line_written_in_pieces_is_one_line() {
    let (log, _) = through_pipe(&[b"[claude-agent-acp 42] half", b" and the rest\n"]);

    let texts: Vec<_> = log.lines().map(|line| parts(line).1).collect();
    assert_eq!(texts, ["[claude-agent-acp 42] half and the rest"]);
}

#[test]
fn an_empty_line_is_kept() {
    let (log, _) = through_pipe(&[b"above\n\nbelow\n"]);

    let texts: Vec<_> = log.lines().map(|line| parts(line).1).collect();
    assert_eq!(texts, ["above", "", "below"]);
}

#[test]
fn a_last_line_without_a_newline_is_still_logged() {
    let (log, _) = through_pipe(&[b"done\nthread 'main' panicked"]);

    let texts: Vec<_> = log.lines().map(|line| parts(line).1).collect();
    assert_eq!(texts, ["done", "thread 'main' panicked"]);
}

#[test]
fn a_flush_marker_is_counted_and_not_logged() {
    let mut marker = FLUSH_MARKER.to_vec();
    marker.push(b'\n');

    let (log, flushes) = through_pipe(&[b"before\n", &marker, b"after\n"]);

    let texts: Vec<_> = log.lines().map(|line| parts(line).1).collect();
    assert_eq!(texts, ["before", "after"]);
    assert_eq!(flushes, 1);
}

#[test]
fn an_unfinished_line_ahead_of_a_flush_marker_is_still_logged() {
    let mut marker = FLUSH_MARKER.to_vec();
    marker.push(b'\n');

    let (log, flushes) = through_pipe(&[b"partial", &marker]);

    let texts: Vec<_> = log.lines().map(|line| parts(line).1).collect();
    assert_eq!(texts, ["partial"]);
    assert_eq!(flushes, 1);
}

#[test]
fn a_flush_waits_for_the_marker_and_gives_up_after_its_timeout() {
    let drained = Drained::default();
    assert!(!drained.wait_past(0, std::time::Duration::from_millis(10)));

    std::thread::scope(|scope| {
        scope.spawn(|| drained.mark());
        assert!(drained.wait_past(0, std::time::Duration::from_secs(5)));
    });
}

/// Security review of #521: an adapter's stderr line that carries an MCP
/// credential reaches the log file without it.
#[test]
fn a_credential_in_a_logged_line_is_replaced() {
    // Every kind there is: the pattern is built from the same list.
    for kind in knot_mcp::CredentialKind::ALL {
        let secret = knot_mcp::Secret::generate(kind);
        let line = format!("[claude-agent-acp 42] invalid mcp config: {{\"headers\":[{{\"value\":\"Bearer {}\"}}]}}",
                           secret.expose());
        let out = String::from_utf8(super::stamped(time::OffsetDateTime::UNIX_EPOCH,
                                                   line.as_bytes())).unwrap();
        assert!(!out.contains(secret.expose()), "{out}");
        assert!(out.contains("<knot-credential>"), "{out}");
    }
    let plain = super::redact_credentials(b"knot-acp: [claude 1] -> session/new (id 2)");
    assert!(matches!(plain, std::borrow::Cow::Borrowed(_)),
            "an ordinary line is not copied");
}

/// One line far past the cap is cut, says so, and the line after it is
/// logged whole: the stamping thread never holds more than the cap of it.
#[test]
fn a_line_past_the_cap_is_cut_and_the_next_one_still_logged() {
    let mut first = vec![b'x'; crate::consts::APP_LOG_MAX_LINE_BYTES * 4];
    first.push(b'\n');

    let (log, _) = through_pipe(&[&first, b"after\n"]);

    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 2, "{} lines", lines.len());
    let (_, cut) = parts(lines[0]);
    assert!(cut.ends_with("... [line cut]"));
    assert!(cut.len() < crate::consts::APP_LOG_MAX_LINE_BYTES + 32,
            "{} bytes",
            cut.len());
    assert_eq!(parts(lines[1]).1, "after");
}

/// #574 review: a credential the cut runs through is redacted, not left as
/// its prefix and the first few characters of the token.
#[test]
fn a_credential_across_the_cut_is_redacted_not_cut_short() {
    let prefix = knot_mcp::CredentialKind::AgentTool.prefix();
    let token = "A1b2C3d4E5f6G7h8I9j0K1l2";
    let cap = crate::consts::APP_LOG_MAX_LINE_BYTES;
    // The prefix and five token characters before the cut, the rest after.
    let mut line = vec![b'x'; cap - prefix.len() - 5];
    line.extend_from_slice(prefix.as_bytes());
    line.extend_from_slice(token.as_bytes());
    line.extend_from_slice(&vec![b'y'; cap]);
    line.push(b'\n');

    let (log, _) = through_pipe(&[&line]);

    assert!(!log.contains(prefix),
            "the prefix survived the cut: ...{}",
            &log[log.len().saturating_sub(80)..]);
    assert!(!log.contains(&token[..5]),
            "token characters survived the cut");
    assert!(log.contains("... [line cut]"));
}
