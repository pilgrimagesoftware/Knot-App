//! Installing a missing adapter into Knot's prefix, end to end through
//! [`AcpSession::start_inner`], against a fake `npm` that behaves like a
//! distribution's packaged one (#558): a global install without `--prefix`
//! fails with `EACCES`, because the global prefix belongs to root.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use knot_acp::AcpError;
use knot_agent_launch::{AdapterConfig, AdapterEnv, InstallMethod};
use knot_core::exec_path::resolve_program_on;
use parking_lot::Mutex;

use crate::acp_session::{AcpSession, ConnectStep, SessionTarget};

/// The adapter's name, as both the spawned command and the binary npm links.
const ADAPTER: &str = "fake-acp";

/// A minimal ACP responder: answers `initialize` and `session/new`.
const RESPONDER: &str = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(echo "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
  method=$(echo "$line" | sed -nE 's/.*"method":"([^"]+)".*/\1/p')
  case "$method" in
    initialize) echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":{\"protocolVersion\":1,\"capabilities\":{}}}" ;;
    session/new) echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":{\"sessionId\":\"sess-installed\"}}" ;;
  esac
done
"#;

/// Directories for one test: where the fake tools live, and Knot's prefix.
struct Sandbox {
    dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self { dir: tempfile::tempdir().expect("tempdir"), }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn prefix(&self) -> PathBuf {
        self.path("knot-adapters")
    }

    /// Writes an executable script at `dir/name`, returning its path.
    fn script(&self, dir: &str, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;

        let dir = self.path(dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join(name);
        std::fs::write(&path, body).expect("write script");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        path
    }

    /// A fake `npm` in `npm-bin`: refuses a global install with no
    /// `--prefix` the way a root-owned prefix does, and otherwise links the
    /// responder into `<prefix>/bin`. Logs every invocation's arguments.
    fn fake_npm(&self) {
        let source = self.script("source", ADAPTER, RESPONDER);
        let log = self.path("npm.log");
        let body = format!(
                           r#"#!/bin/sh
echo "$*" >> '{log}'
prefix=
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) prefix="$2"; shift ;;
  esac
  shift
done
if [ -z "$prefix" ]; then
  echo "npm error code EACCES" >&2
  echo "npm error path /usr/lib/node_modules" >&2
  exit 243
fi
mkdir -p "$prefix/bin" && cp '{source}' "$prefix/bin/{ADAPTER}"
"#,
                           log = log.display(),
                           source = source.display()
        );
        self.script("npm-bin", "npm", &body);
    }

    /// The env a test runs under: this sandbox's prefix over `dirs` (named
    /// within the sandbox) and the system directories the scripts need.
    fn env(&self, dirs: &[&str]) -> AdapterEnv {
        let mut base: Vec<String> = dirs.iter()
                                        .map(|dir| self.path(dir).display().to_string())
                                        .collect();
        base.extend(["/usr/bin".to_owned(), "/bin".to_owned()]);
        AdapterEnv::new(Some(self.prefix()), &base.join(":"))
    }

    fn npm_log(&self) -> String {
        std::fs::read_to_string(self.path("npm.log")).unwrap_or_default()
    }
}

fn npm_adapter() -> AdapterConfig {
    AdapterConfig { command:                   ADAPTER,
                    args:                      &[],
                    supports_resume:           false,
                    supports_permission_modes: false,
                    install:                   Some(InstallMethod { command: "npm",
                                                                    package: "fake-acp-pkg", }), }
}

async fn start(env: &AdapterEnv) -> Result<AcpSession, AcpError> {
    let progress = Arc::new(Mutex::new(ConnectStep::Starting { program: "test" }));
    let target = SessionTarget { cwd: "/tmp/project",
                                 ..SessionTarget::default() };
    let started = tokio::time::timeout(Duration::from_secs(10),
                                       AcpSession::start_inner(&npm_adapter(),
                                                               target,
                                                               &progress,
                                                               env)).await
                                                                    .expect("start timed out");
    started.map(|(session, _options, _events)| session)
}

/// #558's acceptance: where `npm install -g` is refused, the adapter
/// installs into Knot's prefix and the spawn finds it there.
#[tokio::test]
async fn a_missing_adapter_installs_into_knots_prefix_and_launches_from_it() {
    let sandbox = Sandbox::new();
    sandbox.fake_npm();
    let env = sandbox.env(&["npm-bin"]);

    let session = start(&env).await.expect("connect after install");

    assert_eq!(session.session_id(), "sess-installed");
    let installed = sandbox.prefix().join("bin").join(ADAPTER);
    assert_eq!(resolve_program_on(env.search_path(), ADAPTER),
               Some(installed),
               "the adapter should resolve to Knot's prefix");
    let log = sandbox.npm_log();
    assert!(log.contains(&format!("--prefix {}", sandbox.prefix().display())),
            "npm ran as `{log}`");
    session.stop().await;
}

/// An adapter installed before #558, on the ordinary search path, still
/// launches - and nothing is installed over it.
#[tokio::test]
async fn an_adapter_already_on_the_search_path_launches_without_an_install() {
    let sandbox = Sandbox::new();
    sandbox.fake_npm();
    sandbox.script("global-bin", ADAPTER, RESPONDER);
    let env = sandbox.env(&["global-bin", "npm-bin"]);

    let session = start(&env).await.expect("connect to the global install");

    assert_eq!(session.session_id(), "sess-installed");
    assert_eq!(sandbox.npm_log(), "", "npm should not have run");
    assert!(!sandbox.prefix().exists(), "nothing should be installed");
    session.stop().await;
}

/// With no `npm` at all, the error says what to install rather than
/// reporting a spawn failure.
#[tokio::test]
async fn a_missing_npm_is_reported_as_the_installer_not_found() {
    let sandbox = Sandbox::new();
    let env = AdapterEnv::new(Some(sandbox.prefix()),
                              &sandbox.path("empty").display().to_string());

    let error = start(&env).await.err().expect("no npm, no adapter");

    assert!(matches!(error, AcpError::InstallerNotFound { command: "npm" }),
            "got {error:?}");
}

/// Without a prefix there is nowhere Knot may install, so it says so
/// instead of falling back to the global prefix.
#[tokio::test]
async fn without_a_prefix_nothing_is_installed() {
    let sandbox = Sandbox::new();
    sandbox.fake_npm();
    let env = AdapterEnv::new(None, &sandbox.path("npm-bin").display().to_string());

    let error = start(&env).await.err().expect("nowhere to install");

    assert!(matches!(error, AcpError::InstallFailed(_)), "got {error:?}");
    assert_eq!(sandbox.npm_log(), "", "npm should not have run");
    assert!(Path::new(&sandbox.prefix()).read_dir().is_err());
}
