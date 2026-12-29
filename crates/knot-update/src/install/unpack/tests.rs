//! Archives are built here byte by byte, because `tar::Builder` refuses to
//! write the hostile names these tests need.

use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;

use super::*;

enum Entry<'a> {
    File(&'a str, &'a [u8]),
    Dir(&'a str),
    Link(&'a str, &'a str),
    Fifo(&'a str),
    /// A hardlink to an absolute path.
    Hardlink(&'a str, &'a str),
    /// A file or folder whose header grants everyone write access.
    Open(&'a str, EntryType),
    /// A file whose header declares `u64` bytes but carries no body.
    Huge(&'a str, u64),
    /// A PAX extended header holding one record, for the entry after it.
    Pax(&'a [u8]),
}

fn header(name: &str, kind: EntryType, size: u64) -> tar::Header {
    let mut header = tar::Header::new_old();
    let raw = header.as_old_mut();
    raw.name[..name.len()].copy_from_slice(name.as_bytes());
    header.set_entry_type(kind);
    header.set_size(size);
    header.set_mode(0o755);
    header
}

/// A tar.gz of `entries` in a fresh temp folder, plus an empty `dest`.
fn archive(entries: &[Entry<'_>]) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().expect("temp dir");
    let path = root.path().join("update.tar.gz");
    let dest = root.path().join("dest");
    std::fs::create_dir(&dest).expect("dest");
    let gz = GzEncoder::new(File::create(&path).expect("archive"), Compression::fast());
    let mut builder = tar::Builder::new(gz);
    for entry in entries {
        let (mut header, data): (_, &[u8]) = match *entry {
            Entry::File(name, data) => (header(name, EntryType::Regular, data.len() as u64), data),
            Entry::Dir(name) => (header(name, EntryType::Directory, 0), &[]),
            Entry::Link(name, target) => {
                let mut header = header(name, EntryType::Symlink, 0);
                header.as_old_mut().linkname[..target.len()].copy_from_slice(target.as_bytes());
                (header, &[])
            }
            Entry::Fifo(name) => (header(name, EntryType::Fifo, 0), &[]),
            Entry::Hardlink(name, target) => {
                let mut header = header(name, EntryType::Link, 0);
                header.as_old_mut().linkname[..target.len()].copy_from_slice(target.as_bytes());
                (header, &[])
            }
            Entry::Open(name, kind) => {
                let mut header = header(name, kind, 0);
                header.set_mode(0o777);
                (header, &[])
            }
            Entry::Huge(name, size) => (header(name, EntryType::Regular, size), &[]),
            Entry::Pax(record) => {
                // `tar` ignores the record unless its header is ustar or GNU.
                let mut header = tar::Header::new_ustar();
                header.set_entry_type(EntryType::XHeader);
                header.set_size(record.len() as u64);
                (header, record)
            }
        };
        header.set_cksum();
        builder.append(&header, data).expect("append");
    }
    builder.into_inner()
           .expect("tar")
           .finish()
           .expect("gz")
           .flush()
           .expect("flush");
    (root, path, dest)
}

fn unpack_entries(entries: &[Entry<'_>]) -> (tempfile::TempDir, Result<PathBuf>) {
    let (root, path, dest) = archive(entries);
    let result = unpack(&path, &dest, OsStr::new("Knot.app"));
    (root, result)
}

fn assert_refused(entries: &[Entry<'_>]) {
    let (root, result) = unpack_entries(entries);
    assert!(matches!(result, Err(UpdateError::BadArchive(_))),
            "{result:?}");
    assert!(!root.path().join("escaped").exists(),
            "an entry escaped the staging folder");
}

#[test]
fn unpacks_a_bundle_with_internal_links() {
    let (_root, result) = unpack_entries(&[Entry::Dir("Knot.app/"),
                                           Entry::Dir("Knot.app/Contents/"),
                                           Entry::File("Knot.app/Contents/Info.plist", b"plist"),
                                           Entry::Dir("Knot.app/Contents/Versions/"),
                                           Entry::Dir("Knot.app/Contents/Versions/A/"),
                                           Entry::Link("Knot.app/Contents/Versions/Current", "A"),
                                           Entry::Link("Knot.app/Contents/Up",
                                                       "../Contents/Versions")]);
    let bundle = result.expect("unpacked");
    assert_eq!(std::fs::read(bundle.join("Contents/Info.plist")).expect("plist"),
               b"plist");
    assert!(bundle.join("Contents/Versions/Current").is_symlink());
}

#[test]
fn refuses_an_absolute_path() {
    assert_refused(&[Entry::File("/tmp/escaped", b"x")]);
}

#[test]
fn refuses_parent_components() {
    assert_refused(&[Entry::File("Knot.app/../../escaped", b"x")]);
}

#[test]
fn refuses_entries_outside_the_bundle() {
    assert_refused(&[Entry::Dir("Knot.app/"), Entry::File("Other.app/x", b"x")]);
}

#[test]
fn refuses_a_link_out_of_the_bundle() {
    assert_refused(&[Entry::Dir("Knot.app/"),
                     Entry::Link("Knot.app/out", "../escaped")]);
    assert_refused(&[Entry::Dir("Knot.app/"), Entry::Link("Knot.app/out", "/etc")]);
}

#[test]
fn refuses_a_link_that_leaves_through_another_link() {
    let first = || Entry::Link("Knot.app/d/a", "..");
    // `A` is the same link on a case-insensitive volume.
    for target in ["a/..", "A/.."] {
        let second = || Entry::Link("Knot.app/d/b", target);
        assert_refused(&[Entry::Dir("Knot.app/"),
                         Entry::Dir("Knot.app/d/"),
                         first(),
                         second()]);
        assert_refused(&[Entry::Dir("Knot.app/"),
                         Entry::Dir("Knot.app/d/"),
                         second(),
                         first()]);
    }
}

#[test]
fn refuses_an_entry_below_a_link() {
    // `s` is the bundle itself, so `s/l` lands at `Knot.app/l`, where its
    // target leaves the bundle although its path looks deep enough.
    let up = || Entry::Link("Knot.app/d/e/s", "../..");
    assert_refused(&[Entry::Dir("Knot.app/"),
                     Entry::Dir("Knot.app/d/e/"),
                     up(),
                     Entry::Link("Knot.app/d/e/s/l", "../../escaped")]);
    assert_refused(&[Entry::Dir("Knot.app/"),
                     Entry::Dir("Knot.app/d/e/"),
                     up(),
                     Entry::File("Knot.app/d/e/s/f", b"x")]);
}

#[test]
fn an_entry_below_a_link_is_judged_by_the_volumes_own_case_rules() {
    let (root, result) = unpack_entries(&[Entry::Dir("Knot.app/"),
                                          Entry::Dir("Knot.app/d/e/"),
                                          Entry::Link("Knot.app/d/e/s", "../.."),
                                          Entry::File("Knot.app/d/e/S/f", b"x")]);
    // Asked of the volume, not the platform: macOS has both kinds.
    std::fs::write(root.path().join("probe"), b"").expect("probe");
    if root.path().join("PROBE").exists() {
        // `S` is the link `s`.
        assert!(matches!(result, Err(UpdateError::BadArchive(_))),
                "{result:?}");
        assert!(!root.path().join("dest/Knot.app/f").exists());
    }
    else {
        // `S` is a folder of its own.
        assert!(result.expect("unpacked").join("d/e/S/f").is_file());
    }
}

#[test]
fn unpacks_framework_style_chained_links() {
    let (_root, result) =
        unpack_entries(&[Entry::Dir("Knot.app/"),
                         Entry::Dir("Knot.app/F.framework/Versions/A/"),
                         Entry::File("Knot.app/F.framework/Versions/A/F", b"code"),
                         Entry::Link("Knot.app/F.framework/F", "Versions/Current/F"),
                         Entry::Link("Knot.app/F.framework/Versions/Current", "A")]);
    let bundle = result.expect("unpacked");
    assert_eq!(std::fs::read(bundle.join("F.framework/F")).expect("through both links"),
               b"code");
}

#[test]
fn refuses_special_files() {
    assert_refused(&[Entry::Dir("Knot.app/"), Entry::Fifo("Knot.app/pipe")]);
}

#[test]
fn refuses_a_hardlink_even_inside_the_bundle() {
    assert_refused(&[Entry::Dir("Knot.app/"),
                     Entry::Hardlink("Knot.app/h", "/etc/passwd")]);
    assert_refused(&[Entry::Dir("Knot.app/"),
                     Entry::File("Knot.app/a", b"a"),
                     Entry::Hardlink("Knot.app/h", "Knot.app/a")]);
}

#[test]
fn refuses_an_entry_declaring_more_than_the_cap() {
    // Refused from the header alone: there's no body to read.
    let (root, result) = unpack_entries(&[Entry::Dir("Knot.app/"),
                                          Entry::Huge("Knot.app/big", MAX_UNPACKED_BYTES + 1)]);

    assert!(matches!(result, Err(UpdateError::BadArchive(_))),
            "{result:?}");
    assert!(!root.path().join("dest/Knot.app/big").exists());
}

#[test]
fn refuses_a_pax_size_over_the_cap() {
    // The file's own header says 0 bytes; the record before it overrides that.
    // A record starts with its own length, which is 19 with a 10-digit size.
    let record = format!("19 size={}\n", MAX_UNPACKED_BYTES + 1);
    assert_eq!(record.len(), 19, "the record's length prefix");
    let (root, result) = unpack_entries(&[Entry::Dir("Knot.app/"),
                                          Entry::Pax(record.as_bytes()),
                                          Entry::File("Knot.app/big", b"")]);

    assert!(matches!(result, Err(UpdateError::BadArchive(_))),
            "{result:?}");
    assert!(!root.path().join("dest/Knot.app/big").exists());
}

#[test]
fn nothing_unpacked_is_writable_by_others() {
    use std::os::unix::fs::PermissionsExt as _;

    let (_root, result) = unpack_entries(&[Entry::Open("Knot.app/", EntryType::Directory),
                                           Entry::Open("Knot.app/file", EntryType::Regular)]);
    let bundle = result.expect("unpacked");

    for path in [bundle.clone(), bundle.join("file")] {
        let mode = std::fs::metadata(&path).expect("metadata")
                                           .permissions()
                                           .mode();
        assert_eq!(mode & 0o777, 0o755, "{}", path.display());
    }
}

#[test]
fn refuses_an_archive_with_no_bundle() {
    assert_refused(&[]);
}

#[test]
fn link_depth_is_measured_from_the_links_folder() {
    let link = Path::new("Knot.app/Contents/l");
    assert!(check_link(link, Path::new("..")).is_ok());
    assert!(check_link(link, Path::new("../..")).is_err());
    assert!(check_link(link, Path::new("../b/c")).is_ok());
    assert!(check_link(link, Path::new("./../b")).is_ok());
}

#[test]
fn refuses_a_target_with_a_parent_after_a_name() {
    let link = Path::new("Knot.app/Contents/l");
    for target in ["a/..", "a/./..", "../a/..", "a/../../b"] {
        assert!(check_link(link, Path::new(target)).is_err(), "{target}");
    }
}
