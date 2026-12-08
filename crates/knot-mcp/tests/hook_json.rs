//! The hook scripts send and print well-formed JSON whatever the values in
//! it hold, and give up on a Knot that does not answer
//! (`plugin/*/scripts/post.sh`, `startup.sh`).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn script(agent: &str, name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../plugin/{agent}/scripts/{name}"))
}

/// What `knot_json_string` prints for `text`.
fn json_string(text: &str) -> String {
    let output = Command::new("bash").arg("-c")
                                     .arg(format!("source '{}'; knot_json_string \"$1\"",
                                                  script("claude", "post.sh").display()))
                                     .arg("bash")
                                     .arg(text)
                                     .output()
                                     .expect("bash runs");
    String::from_utf8(output.stdout).expect("UTF-8")
}

#[test]
fn a_value_is_printed_as_the_json_string_it_is() {
    for text in ["plain",
                 "a \"quoted\" name",
                 "back\\slash and \\u0041",
                 "line\nbreak\tand\rreturn",
                 "bell\u{7} escape\u{1b} delete\u{7f}",
                 "naïve 日本",
                 ""]
    {
        let printed = json_string(text);
        let parsed: String = serde_json::from_str(&printed).unwrap_or_else(|error| {
                                 panic!("{text:?} printed {printed:?}: {error}")
                             });
        assert_eq!(parsed, text);
    }
}

/// One request a fake Knot received: its path and body.
struct Received {
    path: String,
    body: String,
}

/// A fake Knot on a free port: `/health` answers 200, `/api/v1/agent/register`
/// answers with `register_reply`. Returns the URL and the requests it gets.
fn fake_knot(register_reply: &'static str) -> (String, mpsc::Receiver<Received>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (sent, received) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream
            else {
                return;
            };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            let path = request_line.split_whitespace()
                                   .nth(1)
                                   .unwrap_or("")
                                   .to_owned();
            let mut length = 0;
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).unwrap();
                if header.trim().is_empty() {
                    break;
                }
                if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let reply = if path == "/health" {
                "ok"
            }
            else {
                register_reply
            };
            write!(stream,
                   "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                   reply.len()).unwrap();
            let _ = sent.send(Received { path,
                                         body: String::from_utf8_lossy(&body).into_owned() });
        }
    });
    (url, received)
}

/// Runs `startup.sh` against `url` with hook input `input`.
fn startup(url: &str, input: &str, extra_env: &[(&str, &str)]) -> std::process::Output {
    let mut child = Command::new("bash").arg(script("claude", "startup.sh"))
                                        .env("KNOT_AGENT_ID", "6f2c-agent")
                                        .env("KNOT_MCP_URL", url)
                                        .env("KNOT_MCP_TOKEN", "token")
                                        .env_remove("KNOT_HOOK_DEBUG")
                                        .envs(extra_env.iter().copied())
                                        .stdin(Stdio::piped())
                                        .stdout(Stdio::piped())
                                        .spawn()
                                        .expect("bash runs");
    child.stdin
         .take()
         .unwrap()
         .write_all(input.as_bytes())
         .unwrap();
    child.wait_with_output().expect("the hook finishes")
}

/// A session id and a member's name holding `"` and `\`: the register body
/// Knot receives and the context the hook prints are both valid JSON, and
/// carry the values as they were.
#[test]
fn values_with_quotes_and_backslashes_stay_inside_their_strings() {
    let (url, received) = fake_knot(r#"{"skwadMembers":[{"name":"Ev\"il \\ name","id":"m1","folder":"/f","status":"idle"}]}"#);
    let input = r#"{"source":"startup","session_id":"s\"1\\x"}"#;

    let output = startup(&url, input, &[]);

    let register = received.iter()
                           .find(|request| request.path == "/api/v1/agent/register")
                           .expect("the hook registered");
    let body: serde_json::Value = serde_json::from_str(&register.body).unwrap_or_else(|error| {
                                                                          panic!("{:?}: {error}",
                                                                                 register.body)
                                                                      });
    assert_eq!(body["session_id"], "s\"1\\x");
    assert_eq!(body["agent_id"], "6f2c-agent");

    let printed = String::from_utf8(output.stdout).expect("UTF-8");
    let printed: serde_json::Value =
        serde_json::from_str(printed.trim()).unwrap_or_else(|error| panic!("{printed:?}: {error}"));
    let context = printed["hookSpecificOutput"]["additionalContext"].as_str()
                                                                    .expect("a context");
    assert!(context.contains("Ev\"il \\ name"), "{context}");
}

/// A Knot that takes the connection and never answers does not hold the
/// agent's session start: the hook gives up at its timeout.
#[test]
fn a_knot_that_never_answers_does_not_hold_the_hook() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", listener.local_addr().unwrap());
    let held = std::thread::spawn(move || {
        let connections: Vec<_> = listener.incoming().take(1).collect();
        std::thread::sleep(Duration::from_secs(20));
        drop(connections);
    });

    let started = Instant::now();
    let output = startup(&url,
                         r#"{"source":"startup","session_id":"s"}"#,
                         &[("KNOT_CURL_MAX_TIME", "1")]);

    assert!(started.elapsed() < Duration::from_secs(8),
            "the hook waited {:?}",
            started.elapsed());
    assert!(output.status.success());
    drop(held);
}
