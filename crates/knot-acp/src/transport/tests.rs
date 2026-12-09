//! Unit tests for [`super`]: request pairing, the adapter's pid, and
//! reading through lines the transport skips.

use super::*;

/// A fake ACP "agent": reads each JSON-RPC request line and echoes back
/// a matching response, so tests can exercise request/response pairing
/// without a real ACP-speaking subprocess.
fn echo_command() -> Command {
    let mut command = Command::new("sh");
    command.arg("-c").arg(
        r#"while IFS= read -r line; do id=$(echo "$line" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":{\"echoed\":true}}"; done"#,
    );
    command
}

#[tokio::test]
async fn request_response_pairing() {
    let (transport, _events) = Transport::spawn(echo_command()).expect("spawn");

    let result = transport.request("ping", None).await.expect("response");

    assert_eq!(result, serde_json::json!({ "echoed": true }));
}

#[tokio::test]
async fn concurrent_requests_pair_by_id() {
    let (transport, _events) = Transport::spawn(echo_command()).expect("spawn");

    let (first, second) = tokio::join!(transport.request("a", None), transport.request("b", None));

    assert_eq!(first.expect("first response"),
               serde_json::json!({ "echoed": true }));
    assert_eq!(second.expect("second response"),
               serde_json::json!({ "echoed": true }));
}

/// An adapter line over the limit is dropped and the connection carries
/// on: the request after it is still answered.
#[tokio::test]
async fn an_oversized_line_is_dropped_and_the_transport_stays_alive() {
    let mut command = Command::new("sh");
    command.arg("-c").arg(
        r#"head -c 5000 /dev/zero | tr '\0' x; echo; while IFS= read -r line; do id=$(echo "$line" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":{\"echoed\":true}}"; done"#,
    );
    let (transport, _events) = Transport::spawn_bounded(command, 1024).expect("spawn");

    let result = tokio::time::timeout(std::time::Duration::from_secs(10),
                                      transport.request("ping", None)).await
                                                                      .expect("answered")
                                                                      .expect("response");

    assert_eq!(result, serde_json::json!({ "echoed": true }));
}

#[tokio::test]
async fn the_adapter_subprocess_reports_its_pid() {
    let (transport, _events) = Transport::spawn(echo_command()).expect("spawn");

    let pid = transport.process_id()
                       .expect("a live adapter has a process id");

    assert!(pid > 1, "got {pid}");
    // The spawned `sh` really is this process's child, which is what
    // makes it usable as a session root.
    assert_ne!(pid, std::process::id());
}

/// A fake agent that answers every request, after first writing `prelude`
/// (a shell snippet) to its pipes.
fn answering_after(prelude: &str) -> Command {
    let mut command = Command::new("sh");
    command.arg("-c").arg(format!(
        r#"{prelude}; while IFS= read -r line; do id=$(echo "$line" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":{{\"echoed\":true}}}}"; done"#
    ));
    command
}

async fn answered(transport: &Transport) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(10),
                         transport.request("ping", None)).await
                                                         .expect("answered")
                                                         .expect("response")
}

/// #574 review: a stdout line that is not UTF-8 is dropped and the
/// connection carries on, rather than ending as a broken pipe.
#[tokio::test]
async fn a_stdout_line_that_is_not_utf8_is_dropped_and_the_transport_stays_alive() {
    let (transport, _events) =
        Transport::spawn(answering_after(r"printf '\377\376 junk\n'")).expect("spawn");

    assert_eq!(answered(&transport).await,
               serde_json::json!({ "echoed": true }));
}

/// #574 review: a stderr line that is not UTF-8 does not stop stderr being
/// read. If it did, the 200 KB written after it would fill the pipe, the
/// agent would block writing it, and the request would never be answered.
#[tokio::test]
async fn stderr_keeps_draining_past_a_line_that_is_not_utf8() {
    let prelude = r"printf '\377\376 junk\n' >&2; i=0; while [ $i -lt 2000 ]; do printf '%0100d\n' $i >&2; i=$((i+1)); done";
    let (transport, _events) = Transport::spawn(answering_after(prelude)).expect("spawn");

    assert_eq!(answered(&transport).await,
               serde_json::json!({ "echoed": true }));
}
