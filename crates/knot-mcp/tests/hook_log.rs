//! The hook scripts' debug log (`plugin/*/scripts/log.sh`): off unless asked
//! for, private to the user when on, never written through a folder someone
//! else controls, and never given a hook's payload.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn script(agent: &str, name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../plugin/{agent}/scripts/{name}"))
}

/// Sources `log.sh` and logs one line, with `TMPDIR` at `tmp`, the debug
/// switch at `debug` and the agent id at `agent_id`.
fn log_line(tmp: &Path, debug: Option<&str>, agent_id: &str) {
    let mut command = Command::new("bash");
    command.arg("-c")
           .arg(r#"source "$1"; knot_hook_log Test "status=running""#)
           .arg("bash")
           .arg(script("claude", "log.sh"))
           .env("TMPDIR", tmp)
           .env("KNOT_AGENT_ID", agent_id)
           .env_remove("KNOT_HOOK_DEBUG");
    if let Some(debug) = debug {
        command.env("KNOT_HOOK_DEBUG", debug);
    }
    assert!(command.status().expect("bash runs").success());
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("exists").permissions().mode() & 0o777
}

#[test]
fn nothing_is_logged_unless_debugging_is_on() {
    let tmp = tempfile::tempdir().unwrap();
    log_line(tmp.path(), None, "agent-1");
    log_line(tmp.path(), Some("0"), "agent-1");
    assert!(!tmp.path().join("knot-hooks").exists());
}

#[test]
fn the_log_is_private_to_the_user() {
    let tmp = tempfile::tempdir().unwrap();
    log_line(tmp.path(), Some("1"), "agent-1");
    let folder = tmp.path().join("knot-hooks");
    let file = folder.join("agent-1.log");
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&file), 0o600);
    let text = fs::read_to_string(file).unwrap();
    assert!(text.contains("Test: status=running"), "{text}");
}

#[test]
fn a_log_folder_that_is_a_link_is_not_written_through() {
    let tmp = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), tmp.path().join("knot-hooks")).unwrap();
    log_line(tmp.path(), Some("1"), "agent-1");
    assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 0);
}

#[test]
fn a_log_file_that_is_a_link_is_not_written_through() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("knot-hooks");
    fs::create_dir(&folder).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    let target = tmp.path().join("target.txt");
    fs::write(&target, "").unwrap();
    std::os::unix::fs::symlink(&target, folder.join("agent-1.log")).unwrap();
    log_line(tmp.path(), Some("1"), "agent-1");
    assert_eq!(fs::read_to_string(target).unwrap(), "");
}

#[test]
fn an_agent_id_cannot_name_a_path() {
    let tmp = tempfile::tempdir().unwrap();
    log_line(tmp.path(), Some("1"), "../../escaped");
    assert!(!tmp.path().join("escaped.log").exists());
    assert!(tmp.path().join("knot-hooks/unknown.log").exists());
}

/// The activity hook, run with debugging on, logs what it decided and not
/// what it was handed.
#[test]
fn a_hook_logs_no_payload() {
    let tmp = tempfile::tempdir().unwrap();
    let mut child = Command::new("bash").arg(script("claude", "activity.sh"))
                                        .args(["UserPromptSubmit", "running"])
                                        .env("TMPDIR", tmp.path())
                                        .env("KNOT_HOOK_DEBUG", "1")
                                        .env("KNOT_AGENT_ID", "agent-1")
                                        .env_remove("KNOT_MCP_URL")
                                        .stdin(Stdio::piped())
                                        .spawn()
                                        .expect("bash runs the script");
    {
        use std::io::Write as _;
        child.stdin
             .take()
             .expect("piped stdin")
             .write_all(br#"{"prompt":"secret-prompt-text"}"#)
             .unwrap();
    }
    assert!(child.wait().unwrap().success());
    let text = fs::read_to_string(tmp.path().join("knot-hooks/agent-1.log")).unwrap();
    assert!(text.contains("status=running"), "{text}");
    assert!(!text.contains("secret-prompt-text"), "{text}");
}

/// The Codex copy is the same script.
#[test]
fn both_agents_ship_the_same_logger() {
    assert_eq!(fs::read_to_string(script("claude", "log.sh")).unwrap(),
               fs::read_to_string(script("codex", "log.sh")).unwrap());
}
