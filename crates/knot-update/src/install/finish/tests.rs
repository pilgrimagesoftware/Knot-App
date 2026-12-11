use super::*;
use crate::install::Staging;
use crate::install::test_bundle::{IDENTIFIER, signed_bundle, tamper};

/// A running 1.46.1 and a 1.47.0 staged beside it, as `prepare` leaves them.
struct Setup {
    root:    tempfile::TempDir,
    running: PathBuf,
    args:    FinishArgs,
}

fn exited_pid() -> i32 {
    let mut child = std::process::Command::new("/usr/bin/true").spawn()
                                                               .expect("spawn");
    let pid = i32::try_from(child.id()).expect("pid");
    child.wait().expect("wait");
    pid
}

fn setup() -> Setup {
    let root = tempfile::tempdir().expect("temp dir");
    let running = signed_bundle(root.path(), "Knot.app", IDENTIFIER, "1.46.1");
    let version = Version::new(1, 47, 0);
    let staging = Staging::create(&running, &version).expect("staging");
    signed_bundle(staging.dir(), "Knot.app", IDENTIFIER, "1.47.0");
    let args = FinishArgs { staging: staging.keep(),
                            wait_pid: exited_pid(),
                            version };
    Setup { root,
            running,
            args }
}

const FAST: Wait = Wait { limit: Duration::from_millis(300),
                          poll:  Duration::from_millis(20), };

fn run_with(setup: &Setup, moves: Moves<'_>) -> Result<()> {
    finish_with(&setup.args,
                &setup.running,
                &Version::new(1, 46, 1),
                FAST,
                moves)
}

/// With the real swap.
fn run(setup: &Setup) -> Result<()> {
    run_with(setup,
             Moves { swap:   &mut swap,
                     rename: &mut plain_rename, })
}

fn plain_rename(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)
}

/// A swap on a volume that can't, sending the helper to the fallback.
fn unsupported_swap(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from_raw_os_error(libc::ENOTSUP))
}

fn installed_version(setup: &Setup) -> String {
    let info = plist::Value::from_file(setup.running.join("Contents/Info.plist")).expect("plist");
    info.as_dictionary()
        .and_then(|dict| dict.get("CFBundleShortVersionString"))
        .and_then(plist::Value::as_string)
        .expect("version")
        .to_owned()
}

fn assert_untouched(setup: &Setup) {
    assert_eq!(installed_version(setup), "1.46.1");
    assert!(!setup.root.path().join(".Knot.app.previous").exists());
}

#[test]
fn swaps_in_the_staged_bundle() {
    let setup = setup();
    run(&setup).expect("finished");
    assert_eq!(installed_version(&setup), "1.47.0");
    assert!(!setup.root.path().join(".Knot.app.previous").exists());
    assert!(!setup.args.staging.exists());
}

#[test]
fn without_swap_support_two_renames_install_it() {
    let setup = setup();
    run_with(&setup,
             Moves { swap:   &mut unsupported_swap,
                     rename: &mut plain_rename, }).expect("finished");
    assert_eq!(installed_version(&setup), "1.47.0");
    assert!(!setup.root.path().join(".Knot.app.previous").exists());
    assert!(!setup.args.staging.exists());
}

#[test]
fn a_failed_swap_changes_nothing() {
    let setup = setup();
    let mut renames = 0;
    let result = run_with(&setup,
                          Moves { swap:   &mut |_, _| Err(io::Error::other("I/O error")),
                                  rename: &mut |_, _| {
                                      renames += 1;
                                      Ok(())
                                  }, });
    assert!(matches!(result, Err(UpdateError::Io(_))), "{result:?}");
    assert_eq!(renames, 0, "no fallback for a swap that was supported");
    assert_untouched(&setup);
}

#[test]
fn a_failed_second_rename_rolls_back() {
    let setup = setup();
    let mut calls = 0;
    let result = run_with(&setup,
                          Moves { swap:   &mut unsupported_swap,
                                  rename: &mut |from, to| {
                                      calls += 1;
                                      if calls == 2 {
                                          return Err(io::Error::other("disk full"));
                                      }
                                      std::fs::rename(from, to)
                                  }, });
    assert!(matches!(result, Err(UpdateError::Io(_))), "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn a_parent_that_never_exits_times_out() {
    let mut setup = setup();
    setup.args.wait_pid = i32::try_from(std::process::id()).expect("pid");
    let result = run(&setup);
    assert!(matches!(result, Err(UpdateError::StillRunning)),
            "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn refuses_a_staging_folder_elsewhere() {
    let mut setup = setup();
    let elsewhere = tempfile::tempdir().expect("elsewhere");
    let foreign = elsewhere.path().join(".Knot.app.update-1.47.0");
    std::fs::rename(&setup.args.staging, &foreign).expect("move");
    setup.args.staging = foreign;
    let result = run(&setup);
    assert!(matches!(result, Err(UpdateError::BadStaging { .. })),
            "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn refuses_a_symlinked_staging_folder() {
    let mut setup = setup();
    let elsewhere = tempfile::tempdir().expect("elsewhere");
    let real = elsewhere.path().join("real");
    std::fs::rename(&setup.args.staging, &real).expect("move");
    std::os::unix::fs::symlink(&real, &setup.args.staging).expect("symlink");
    let result = run(&setup);
    assert!(matches!(result, Err(UpdateError::BadStaging { .. })),
            "{result:?}");
    assert_untouched(&setup);
    setup.args.staging = real;
}

fn assert_refused_as(setup: &Setup, reason: &str) {
    let result = run(setup);
    assert!(matches!(&result, Err(UpdateError::BadStaging { reason: why, .. }) if *why == reason),
            "{result:?}");
    assert_untouched(setup);
}

#[test]
fn refuses_a_staging_folder_open_to_other_users() {
    let setup = setup();
    std::fs::set_permissions(&setup.args.staging, std::fs::Permissions::from_mode(0o755))
        .expect("chmod");
    assert_refused_as(&setup, "open to other users");
}

#[test]
fn refuses_a_folder_beside_the_bundle_that_isnt_a_staging_folder() {
    let mut setup = setup();
    let other = setup.root.path().join("Knot copy");
    std::fs::rename(&setup.args.staging, &other).expect("move");
    setup.args.staging = other;
    assert_refused_as(&setup, "not a staging folder");
}

#[test]
fn refuses_a_bundle_altered_after_verification() {
    let setup = setup();
    tamper(&setup.args.staging.join("Knot.app"));
    let result = run(&setup);
    assert!(matches!(result, Err(UpdateError::CodeSignature(_))),
            "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn refuses_a_version_that_is_not_newer() {
    let mut setup = setup();
    setup.args.version = Version::new(1, 46, 1);
    let result = run(&setup);
    assert!(matches!(result, Err(UpdateError::BundleMismatch(_))),
            "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn arguments_round_trip_and_reject_extras() {
    let args = FinishArgs { staging:  "/Applications/.Knot.app.update-1.47.0".into(),
                            wait_pid: 42,
                            version:  Version::new(1, 47, 0), };
    assert_eq!(FinishArgs::parse(&args.to_args()).expect("helper mode")
                                                 .expect("parsed"),
               args);
    assert!(FinishArgs::parse(&["--other".into()]).is_none());
    assert!(FinishArgs::parse(&[]).is_none());
    assert!(matches!(FinishArgs::parse(&[FINISH_UPDATE_ARG.into()]), Some(Err(_))));
    let mut zero = args.to_args();
    zero[3] = "0".into();
    assert!(matches!(FinishArgs::parse(&zero), Some(Err(_))));
}
