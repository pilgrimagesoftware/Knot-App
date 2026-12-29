//! That ending an npm call ends the scripts it started, whichever way the
//! call ends, and nothing else.
//!
//! The stand-in for npm is `sh -c <script>`, not a script file: running a
//! file just written fails now and then on Linux with "Text file busy"
//! (#699).

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;

use knot_acp::{AcpError, Result as AcpResult};
use knot_agent_launch::{AdapterEnv, InstallMethod};

use super::{NpmGroups, NpmTree};
use crate::acp_session::install::NpmCall;
use crate::acp_session::install::tests::exits_soon;

/// Starts a "lifecycle script" in the background, writes its pid to `$0`, and
/// waits for it as npm does.
const NPM_WITH_A_SCRIPT: &str = r#"sleep 30 & echo $! > "$0.tmp"; mv "$0.tmp" "$0"; wait"#;

/// A process in a group of its own that no npm call started. Killed on drop,
/// so a failed assertion leaves nothing behind.
struct Bystander(Child);

impl Bystander {
    fn start() -> Self {
        use std::os::unix::process::CommandExt;

        Self(Command::new("sleep").arg("30")
                                  .process_group(0)
                                  .spawn()
                                  .expect("sleep starts"))
    }

    fn is_running(&mut self) -> bool {
        self.0.try_wait().expect("try_wait works").is_none()
    }
}

impl Drop for Bystander {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

/// Runs [`NPM_WITH_A_SCRIPT`] through [`NpmCall::run`].
async fn run_npm(pid_file: &Path, timeout: Duration) -> AcpResult<std::process::Output> {
    let env = AdapterEnv::new(None, "/usr/bin:/bin");
    let npm = NpmCall { install: InstallMethod { command: "sh",
                                                 package: "fake-acp-pkg", },
                        env: &env,
                        shown: "npm install",
                        timeout,
                        fail: AcpError::InstallFailed };
    npm.run(["-c".as_ref(),
             NPM_WITH_A_SCRIPT.as_ref(),
             pid_file.as_os_str()])
       .await
}

/// The script's pid, once npm has written it.
async fn script_pid(pid_file: &Path) -> String {
    for _ in 0..100 {
        if let Ok(pid) = std::fs::read_to_string(pid_file) {
            return pid.trim().to_owned();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("npm never started its script");
}

fn pid_file(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("script.pid")
}

/// #628's acceptance.
#[tokio::test]
async fn a_timeout_kills_npms_scripts_and_spares_an_unrelated_process() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut bystander = Bystander::start();

    let result = run_npm(&pid_file(&dir), Duration::from_secs(2)).await;

    assert!(matches!(&result, Err(AcpError::InstallFailed(message))
                                  if message.contains("did not finish within 2s")),
            "got {result:?}");
    let script = script_pid(&pid_file(&dir)).await;
    assert!(exits_soon(&script).await,
            "npm's script (pid {script}) outlived the timeout");
    assert!(bystander.is_running(), "an unrelated process was killed");
}

/// A connect attempt that gives up drops the install rather than waiting for
/// its timeout.
#[tokio::test]
async fn cancelling_the_call_kills_npms_scripts() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = pid_file(&dir);

    let script = tokio::select! {
        result = run_npm(&file, Duration::from_secs(30)) => panic!("npm ended: {result:?}"),
        script = script_pid(&file) => script,
    };

    assert!(exits_soon(&script).await,
            "npm's script (pid {script}) outlived the cancelled call");
}

/// Quitting ends the calls still running, but not a group whose npm finished.
/// On groups of the test's own: `stop_running_npm` would end the other tests'
/// calls.
#[test]
fn quitting_kills_running_calls_but_not_finished_ones() {
    static GROUPS: NpmGroups = NpmGroups::new();
    let mut running = Bystander::start();
    let mut finished = Bystander::start();
    let _tree = NpmTree::new(&GROUPS, Some(running.0.id()));
    NpmTree::new(&GROUPS, Some(finished.0.id())).finished();

    GROUPS.kill_all();

    let status = running.0.wait().expect("wait works");
    assert!(!status.success(), "the running call was not killed");
    assert!(finished.is_running(), "a finished call's group was killed");
}
