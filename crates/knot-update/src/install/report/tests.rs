use std::io;

use super::*;

fn failed_report() -> Report {
    Report { version: Version::new(1, 47, 0),
             error:   Some("refused".to_owned()), }
}

#[test]
fn a_report_is_read_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let report = failed_report();
    report.write(dir.path()).expect("write");
    assert_eq!(Report::take(dir.path()).expect("a report")
                                       .expect("readable"),
               report);
    assert!(Report::take(dir.path()).is_none());
}

#[test]
fn the_version_round_trips_as_semver() {
    let dir = tempfile::tempdir().expect("temp dir");
    let report = Report { version: Version::parse("1.48.0-rc.1+build.7").expect("version"),
                          error:   None, };
    report.write(dir.path()).expect("write");
    let raw = std::fs::read_to_string(dir.path().join(UPDATE_RESULT_FILE)).expect("read");
    // Same on-disk shape as the earlier `String` field.
    assert!(raw.contains(r#""version": "1.48.0-rc.1+build.7""#), "{raw}");
    assert_eq!(Report::take(dir.path()).expect("a report")
                                       .expect("readable"),
               report);
}

#[test]
fn a_truncated_report_is_unreadable_not_missing_and_is_removed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(UPDATE_RESULT_FILE);
    std::fs::write(&path, br#"{"version": "1.47.0", "err"#).expect("write");
    assert!(matches!(Report::take(dir.path()),
                     Some(Err(UnreadableReport::Corrupt(_)))));
    assert!(!path.exists());
    assert!(Report::take(dir.path()).is_none());
}

#[test]
fn a_report_with_a_bad_version_is_unreadable() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::write(dir.path().join(UPDATE_RESULT_FILE),
                   br#"{"version": "not a version", "error": null}"#).expect("write");
    assert!(matches!(Report::take(dir.path()),
                     Some(Err(UnreadableReport::Corrupt(_)))));
}

#[test]
fn a_failed_write_leaves_no_partial_report() {
    let dir = tempfile::tempdir().expect("temp dir");
    let written = failed_report().write_with(dir.path(), |file, bytes| {
                                     file.write_all(&bytes[..bytes.len() / 2])?;
                                     Err(io::Error::other("disk full"))
                                 });
    assert!(written.is_err());
    assert!(!dir.path().join(UPDATE_RESULT_FILE).exists());
    assert!(!dir.path().join(UPDATE_RESULT_TEMP_FILE).exists());
}

#[test]
fn a_failed_write_keeps_the_earlier_report_whole() {
    let dir = tempfile::tempdir().expect("temp dir");
    let earlier = failed_report();
    earlier.write(dir.path()).expect("write");
    let written = Report { version: Version::new(1, 48, 0),
                           error:   None, }.write_with(dir.path(), |file, bytes| {
                                               file.write_all(&bytes[..3])?;
                                               Err(io::Error::other("disk full"))
                                           });
    assert!(written.is_err());
    assert_eq!(Report::take(dir.path()).expect("a report")
                                       .expect("readable"),
               earlier);
}

#[test]
fn a_leftover_temp_file_means_the_update_did_not_finish() {
    let dir = tempfile::tempdir().expect("temp dir");
    let temp = dir.path().join(UPDATE_RESULT_TEMP_FILE);
    std::fs::write(&temp, b"{\"vers").expect("write");
    assert!(matches!(Report::take(dir.path()),
                     Some(Err(UnreadableReport::Interrupted))));
    assert!(!temp.exists());
    assert!(Report::take(dir.path()).is_none());
}

#[test]
fn no_report_is_none() {
    let dir = tempfile::tempdir().expect("temp dir");
    assert!(Report::take(dir.path()).is_none());
}
