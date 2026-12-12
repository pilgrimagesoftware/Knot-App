use super::*;
use crate::install::Staging;
use crate::install::test_bundle::{IDENTIFIER, archive, artifact, signed_bundle, tamper};

mod signed_record;

const URL: &str = "https://dl.test/Knot.app.tar.gz";

/// A running 1.46.1, and 1.47.0's archive staged beside it as `prepare`
/// leaves it. `artifact` is what the signed record says that archive is.
struct Setup {
    root:     tempfile::TempDir,
    running:  PathBuf,
    args:     FinishArgs,
    artifact: Artifact,
}

fn exited_pid() -> i32 {
    let mut child = std::process::Command::new("/usr/bin/true").spawn()
                                                               .expect("spawn");
    let pid = i32::try_from(child.id()).expect("pid");
    child.wait().expect("wait");
    pid
}

fn setup() -> Setup {
    let release = tempfile::tempdir().expect("release");
    setup_with(&signed_bundle(release.path(), "Knot.app", IDENTIFIER, "1.47.0"))
}

/// Stages `release`'s archive, recorded as the signed 1.47.0.
fn setup_with(release: &Path) -> Setup {
    let root = tempfile::tempdir().expect("temp dir");
    let running = signed_bundle(root.path(), "Knot.app", IDENTIFIER, "1.46.1");
    let version = Version::new(1, 47, 0);
    let staging = Staging::create(&running, &version).expect("staging");
    let body = archive(release);
    std::fs::write(staging.archive(), &body).expect("archive");
    let args = FinishArgs { staging: staging.keep(),
                            wait_pid: exited_pid(),
                            version };
    Setup { root,
            running,
            args,
            artifact: artifact(URL, &body) }
}

const FAST: Wait = Wait { limit: Duration::from_millis(300),
                          poll:  Duration::from_millis(20), };

fn run_with(setup: &Setup, moves: Moves<'_>) -> Result<()> {
    let signed = |_: &Path, _: &Version| Ok(setup.artifact.clone());
    run_signed(setup, &signed, moves)
}

fn run_signed(setup: &Setup, signed: SignedArtifact<'_>, moves: Moves<'_>) -> Result<()> {
    finish_with(&setup.args,
                Running { bundle:  &setup.running,
                          version: &Version::new(1, 46, 1), },
                signed,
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
fn a_failed_rollback_reports_both_errors_and_where_the_old_copy_is() {
    let setup = setup();
    let mut calls = 0;
    let result = run_with(&setup,
                          Moves { swap:   &mut unsupported_swap,
                                  rename: &mut |from, to| {
                                      calls += 1;
                                      if calls == 1 {
                                          return std::fs::rename(from, to);
                                      }
                                      Err(io::Error::other(format!("rename {calls} failed")))
                                  }, });
    let previous = setup.root.path().join(".Knot.app.previous");
    match result {
        Err(UpdateError::RollbackFailed { error,
                                          rollback,
                                          previous: reported,
                                          running, }) => {
            assert_eq!(error.to_string(), "rename 2 failed");
            assert_eq!(rollback.to_string(), "rename 3 failed");
            assert_eq!(reported, previous);
            assert_eq!(running, setup.running);
        }
        other => panic!("expected RollbackFailed, got {other:?}"),
    }
    assert!(previous.join("Contents/Info.plist").is_file(),
            "the old copy is where the report says");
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
fn refuses_an_archive_altered_after_verification() {
    let setup = setup();
    let other = tempfile::tempdir().expect("other");
    let altered = signed_bundle(other.path(), "Knot.app", IDENTIFIER, "1.47.0");
    tamper(&altered);
    std::fs::write(setup.args.staging.join(crate::consts::STAGED_ARCHIVE),
                   archive(&altered)).expect("replace archive");
    let result = run(&setup);
    assert!(matches!(result,
                     Err(UpdateError::DigestMismatch | UpdateError::SizeMismatch { .. })),
            "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn refuses_a_signed_archive_whose_bundle_fails_its_code_signature() {
    let release = tempfile::tempdir().expect("release");
    let broken = signed_bundle(release.path(), "Knot.app", IDENTIFIER, "1.47.0");
    tamper(&broken);
    let setup = setup_with(&broken);
    let result = run(&setup);
    assert!(matches!(result, Err(UpdateError::CodeSignature(_))),
            "{result:?}");
    assert_untouched(&setup);
}

#[test]
fn installs_the_signed_archive_not_a_bundle_left_in_the_staging_folder() {
    let setup = setup();
    signed_bundle(&setup.args.staging, "Knot.app", IDENTIFIER, "1.48.0");
    run(&setup).expect("finished");
    assert_eq!(installed_version(&setup), "1.47.0");
}

#[test]
fn refuses_a_staging_folder_already_holding_an_unpacked_update() {
    let setup = setup();
    let unpacked = setup.args.staging.join(crate::consts::UNPACKED_DIR);
    std::fs::create_dir(&unpacked).expect("unpacked");
    signed_bundle(&unpacked, "Knot.app", IDENTIFIER, "1.47.0");
    assert_refused_as(&setup, "it already holds an unpacked update");
}

#[test]
fn cleans_up_the_canonical_staging_folder() {
    let mut setup = setup();
    // The same folder, reached through a linked ancestor: it passes the
    // checks (they canonicalize), and the cleanup must remove the folder
    // itself, not the path it was given.
    let links = tempfile::tempdir().expect("links");
    let via = links.path().join("via");
    std::os::unix::fs::symlink(setup.root.path(), &via).expect("symlink");
    let real = setup.args.staging.clone();
    setup.args.staging = via.join(real.file_name().expect("name"));
    run(&setup).expect("finished");
    assert!(!real.exists());
    assert!(via.exists(), "the link isn't what's removed");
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
