//! Fixture bundles for the install tests: a real, ad-hoc signed `Knot.app`
//! whose executable is a copy of `/usr/bin/true`.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::consts::CODESIGN;

pub(crate) const IDENTIFIER: &str = "app.knot.test";

/// Writes `<parent>/<name>` with `identifier` and `version`, ad-hoc signed.
pub(crate) fn signed_bundle(parent: &Path, name: &str, identifier: &str, version: &str) -> PathBuf {
    let bundle = parent.join(name);
    let contents = bundle.join("Contents");
    std::fs::create_dir_all(contents.join("MacOS")).expect("MacOS");
    std::fs::create_dir_all(contents.join("Resources")).expect("Resources");
    let mut info = plist::Dictionary::new();
    for (key, value) in [("CFBundleIdentifier", identifier),
                         ("CFBundleShortVersionString", version),
                         ("CFBundleExecutable", "knot"),
                         ("CFBundlePackageType", "APPL")]
    {
        info.insert(key.to_owned(), value.into());
    }
    plist::Value::Dictionary(info).to_file_xml(contents.join("Info.plist"))
                                  .expect("Info.plist");
    std::fs::copy("/usr/bin/true", contents.join("MacOS/knot")).expect("executable");
    std::fs::write(contents.join("Resources/notes.txt"), "signed").expect("resource");
    let signed = Command::new(CODESIGN).args(["--force", "--deep", "--sign", "-"])
                                       .arg(&bundle)
                                       .output()
                                       .expect("codesign");
    assert!(signed.status.success(),
            "codesign: {}",
            String::from_utf8_lossy(&signed.stderr));
    bundle
}

/// Changes a signed resource, which breaks the seal.
pub(crate) fn tamper(bundle: &Path) {
    std::fs::write(bundle.join("Contents/Resources/notes.txt"), "tampered").expect("tamper");
}

/// `bundle` as the release workflow ships it: a tar.gz with the bundle at
/// its root.
pub(crate) fn archive(bundle: &Path) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    tar.follow_symlinks(false);
    let name = bundle.file_name().expect("bundle name");
    tar.append_dir_all(name, bundle).expect("append");
    tar.into_inner().expect("tar").finish().expect("gz")
}

/// The manifest entry for `body` at `url`.
pub(crate) fn artifact(url: &str, body: &[u8]) -> crate::manifest::Artifact {
    use sha2::Digest;
    crate::manifest::Artifact { url:    url.to_owned(),
                                size:   body.len() as u64,
                                sha256: sha2::Sha256::digest(body).into(), }
}
