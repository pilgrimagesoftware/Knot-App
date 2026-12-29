//! #585 on Windows: installing an adapter into Knot's prefix with a fake
//! `npm.cmd`, then resolving and launching it from the same [`AdapterEnv`];
//! r597's process-tree kill; and #629's `taskkill` lookup. Windows only: the
//! fakes are `.cmd` and PowerShell scripts.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use knot_acp::AcpError;
use knot_agent_launch::{AdapterConfig, AdapterEnv, InstallMethod};
use knot_core::exec_path::resolve_program_on;
use parking_lot::Mutex;

use super::{NpmCall, taskkill, taskkill_path};
use crate::acp_session::{AcpSession, ConnectStep, SessionTarget};

/// The adapter's name, as both the spawned command and the shim npm writes.
const ADAPTER: &str = "fake-acp";

/// The unix tests' `RESPONDER`, in PowerShell: answers `initialize`, and
/// `session/new` with session `sess-1` and one `hi` text delta.
const RESPONDER: &str = r#"
while ($null -ne ($line = [Console]::In.ReadLine())) {
  $message = $line | ConvertFrom-Json
  $replies = @()
  if ($message.method -eq 'initialize') {
    $replies += @{ jsonrpc = '2.0'; id = $message.id; result = @{ protocolVersion = 1; capabilities = @{} } }
  } elseif ($message.method -eq 'session/new') {
    $replies += @{ jsonrpc = '2.0'; id = $message.id; result = @{ sessionId = 'sess-1' } }
    $replies += @{ jsonrpc = '2.0'; method = 'session/update'; params = @{ sessionUpdate = 'text_delta'; text = 'hi' } }
  }
  foreach ($reply in $replies) {
    [Console]::Out.WriteLine(($reply | ConvertTo-Json -Compress -Depth 5))
    [Console]::Out.Flush()
  }
}
"#;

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

    fn write(&self, dir: &str, name: &str, body: &str) -> PathBuf {
        let dir = self.path(dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join(name);
        std::fs::write(&path, body).expect("write");
        path
    }

    /// A fake `npm.cmd` laid out like Node.js's: beside an extensionless
    /// `npm` that must not be picked. It refuses an install with no
    /// `--prefix`, and otherwise writes the adapter's `.cmd` shim into
    /// `<prefix>` itself - npm's Windows global layout, with no `bin`.
    fn fake_npm(&self) {
        let responder = self.write("source", "responder.ps1", RESPONDER);
        let shim = self.write("source",
                              &format!("{ADAPTER}.cmd"),
                              &format!("@powershell -NoProfile -ExecutionPolicy Bypass -File \
                                        \"{}\"\r\n",
                                       responder.display()));
        self.write("npm-bin", "npm", "#!/bin/sh\nexit 99\n");
        let body = format!("@echo off\r\n\
                            set \"prefix=\"\r\n\
                            :next\r\n\
                            if \"%~1\"==\"\" goto done\r\n\
                            if \"%~1\"==\"--prefix\" set \"prefix=%~2\"\r\n\
                            shift\r\n\
                            goto next\r\n\
                            :done\r\n\
                            if not defined prefix (\r\n\
                            echo npm error code EACCES 1>&2\r\n\
                            exit /b 243\r\n\
                            )\r\n\
                            if not exist \"%prefix%\" mkdir \"%prefix%\"\r\n\
                            copy /y \"{}\" \"%prefix%\\{ADAPTER}.cmd\" >nul\r\n",
                           shim.display());
        self.write("npm-bin", "npm.cmd", &body);
    }

    /// The env a test runs under: this sandbox's prefix over `dirs` and the
    /// runner's own `PATH`, for `cmd.exe` and `powershell.exe`.
    fn env(&self, dirs: &[&str]) -> AdapterEnv {
        let system = std::env::var_os("PATH").unwrap_or_default();
        let entries = dirs.iter()
                          .map(|dir| self.path(dir))
                          .chain(std::env::split_paths(&system));
        let base = std::env::join_paths(entries).expect("join PATH");
        AdapterEnv::new(Some(self.prefix()), &base.to_string_lossy())
    }
}

fn npm_adapter() -> AdapterConfig {
    AdapterConfig { command:                   ADAPTER,
                    args:                      &[],
                    supports_resume:           false,
                    supports_permission_modes: false,
                    install:                   Some(npm_install()), }
}

fn npm_install() -> InstallMethod {
    InstallMethod { command: "npm",
                    package: "fake-acp-pkg", }
}

/// #585's acceptance: the install lands where the spawn looks, and the
/// `.cmd` shim launches.
#[tokio::test]
async fn a_missing_adapter_installs_into_knots_prefix_and_launches_from_it() {
    let sandbox = Sandbox::new();
    sandbox.fake_npm();
    let env = sandbox.env(&["npm-bin"]);
    let progress = Arc::new(Mutex::new(ConnectStep::Starting { program: "test" }));
    let target = SessionTarget { cwd: r"C:\",
                                 ..SessionTarget::default() };

    // PowerShell starts slowly on a CI runner; the bound only stops a hang.
    let started = tokio::time::timeout(Duration::from_secs(60),
                                       AcpSession::start_inner(&npm_adapter(),
                                                               target,
                                                               &progress,
                                                               &env)).await
                                                                     .expect("start timed out");
    let (session, _options, _events) = started.expect("connect after install");

    assert_eq!(session.session_id(), "sess-1");
    assert_eq!(resolve_program_on(env.search_path(), ADAPTER),
               Some(sandbox.prefix().join(format!("{ADAPTER}.cmd"))),
               "the adapter should resolve to the shim in Knot's prefix");
    session.stop().await;
}

/// r597: a timed-out `npm.cmd` takes its child with it. The child here is
/// PowerShell sleeping, standing in for `node`.
#[tokio::test]
async fn a_timed_out_npm_cmd_is_killed_with_its_children() {
    let sandbox = Sandbox::new();
    let pid_file = sandbox.path("child.pid");
    sandbox.write("npm-bin",
                  "npm.cmd",
                  &format!("@powershell -NoProfile -Command \"$PID | Out-File -Encoding ascii \
                            '{}'; Start-Sleep 120\"\r\n",
                           pid_file.display()));
    let env = sandbox.env(&["npm-bin"]);
    let npm = NpmCall { install: npm_install(),
                        env:     &env,
                        shown:   "npm view fake-acp-pkg version",
                        timeout: Duration::from_secs(15),
                        fail:    AcpError::UpdateCheckFailed, };

    let result = npm.run(["view"]).await;

    assert!(matches!(&result, Err(AcpError::UpdateCheckFailed(message))
                                  if message.contains("did not finish")),
            "got {result:?}");
    let pid = std::fs::read_to_string(&pid_file).expect("the child wrote its pid");
    let pid = pid.trim();
    let mut alive = true;
    for _ in 0..50 {
        let listed =
            std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"])
                                                  .output()
                                                  .expect("run tasklist");
        alive = String::from_utf8_lossy(&listed.stdout).contains(pid);
        if !alive {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(!alive,
            "npm's child (pid {pid}) still runs after the timeout");
}

/// #629: `taskkill` is only ever run from System32, by absolute path.
#[test]
fn taskkill_is_the_one_in_system32() {
    assert_eq!(taskkill_path(Some(r"C:\Windows".into())),
               Some(PathBuf::from(r"C:\Windows\System32\taskkill.exe")));
}

/// #629: with no usable `SystemRoot` there is no path, and no fallback to a
/// name Windows would search for.
#[test]
fn taskkill_has_no_path_without_an_absolute_system_root() {
    for root in [None, Some(""), Some("Windows"), Some(r"\Windows")] {
        assert_eq!(taskkill_path(root.map(Into::into)), None, "for {root:?}");
    }
}

/// #629: both ways `taskkill` fails reach the caller, which logs them.
#[tokio::test]
async fn a_failed_taskkill_is_an_error() {
    let sandbox = Sandbox::new();
    let missing = taskkill(&sandbox.path("taskkill.exe"), u32::MAX).await;
    assert_eq!(missing.expect_err("nothing to spawn").kind(),
               std::io::ErrorKind::NotFound);

    let system = taskkill_path(std::env::var_os("SystemRoot")).expect("SystemRoot is set");
    // Windows pids are multiples of four, so this one is never in use.
    let refused = taskkill(&system, u32::MAX).await;
    assert_eq!(refused.expect_err("no such process").kind(),
               std::io::ErrorKind::Other);
}
