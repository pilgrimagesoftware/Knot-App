//! Installing a missing adapter into Knot's prefix, end to end through
//! [`AcpSession::start_inner`], against a fake `npm` that behaves like a
//! distribution's packaged one (#558): a global install without `--prefix`
//! fails with `EACCES`, because the global prefix belongs to root.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use knot_acp::AcpError;
use knot_agent_launch::{AdapterConfig, AdapterEnv, InstallMethod};
use knot_core::exec_path::resolve_program_on;
use parking_lot::Mutex;

use super::{NpmCall, stderr_tail};
use crate::acp_session::tests::RESPONDER;
use crate::acp_session::{AcpSession, ConnectStep, SessionTarget};

/// The adapter's name, as both the spawned command and the binary npm links.
const ADAPTER: &str = "fake-acp";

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

    assert_eq!(session.session_id(), "sess-1");
    let installed = env.bin_dir().expect("a prefix").join(ADAPTER);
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

    assert_eq!(session.session_id(), "sess-1");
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
    assert!(sandbox.prefix().read_dir().is_err());
}

/// A fake `npm` that records its pid, then hangs: `exec` makes the hang
/// npm's own process, so killing npm is what ends it.
fn hung_npm(sandbox: &Sandbox) -> PathBuf {
    let pid_file = sandbox.path("npm.pid");
    sandbox.script("npm-bin",
                   "npm",
                   &format!("#!/bin/sh\necho $$ > '{}'\nexec sleep 30\n",
                            pid_file.display()));
    pid_file
}

/// Whether `pid` has exited within a few seconds. A zombie counts: it has
/// exited and only waits for tokio's reaper.
pub(super) async fn exits_soon(pid: &str) -> bool {
    for _ in 0..50 {
        let ps = std::process::Command::new("ps").args(["-o", "stat=", "-p", pid])
                                                 .output()
                                                 .expect("run ps");
        if !ps.status.success() || String::from_utf8_lossy(&ps.stdout).trim().starts_with('Z') {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}

/// #597's acceptance: an npm that hangs past the timeout is reported as
/// timed out, and is killed rather than left running.
#[tokio::test]
async fn a_hung_npm_times_out_and_is_killed() {
    let sandbox = Sandbox::new();
    let pid_file = hung_npm(&sandbox);
    let env = sandbox.env(&["npm-bin"]);
    let npm = NpmCall { install: npm_adapter().install.expect("npm install method"),
                        env:     &env,
                        shown:   "npm view fake-acp-pkg version",
                        timeout: Duration::from_secs(1),
                        fail:    AcpError::UpdateCheckFailed, };

    let result = tokio::time::timeout(Duration::from_secs(10), npm.run(["view"])).await
                                                                               .expect("the npm call itself hung");

    assert!(matches!(&result, Err(AcpError::UpdateCheckFailed(message))
                                  if message.contains("did not finish within 1s")),
            "got {result:?}");
    let pid = std::fs::read_to_string(&pid_file).expect("npm wrote its pid");
    let pid = pid.trim();
    assert!(exits_soon(pid).await,
            "npm (pid {pid}) still runs after the timeout");
}

/// A failed install's error keeps npm's last lines, where its summary is,
/// not all of its stderr.
#[tokio::test]
async fn a_failed_install_reports_only_the_end_of_npms_stderr() {
    let sandbox = Sandbox::new();
    sandbox.script("npm-bin",
                   "npm",
                   "#!/bin/sh\nfor i in $(seq 1 500); do echo \"npm notice $i\" >&2; done\n\
                    echo 'npm error code E404' >&2\nexit 1\n");
    let env = sandbox.env(&["npm-bin"]);
    let install = npm_adapter().install.expect("npm install method");

    let error = super::run_install(install, &env).await
                                                 .expect_err("npm exits 1");

    let AcpError::InstallFailed(message) = &error
    else {
        panic!("got {error:?}");
    };
    assert!(message.contains("npm error code E404"), "{message}");
    assert!(message.contains("481 earlier lines omitted"), "{message}");
    assert!(!message.contains("npm notice 481\n"), "{message}");
}

#[test]
fn stderr_tail_keeps_short_stderr_whole() {
    assert_eq!(stderr_tail(b"  one\ntwo\n\n", 5), "one\ntwo");
}

#[test]
fn stderr_tail_keeps_the_last_lines_and_counts_the_rest() {
    let stderr = (1..=30).map(|line| format!("line {line}"))
                         .collect::<Vec<_>>()
                         .join("\n");

    let tail = stderr_tail(stderr.as_bytes(), 3);

    assert_eq!(tail,
               "(27 earlier lines omitted)\nline 28\nline 29\nline 30");
}
