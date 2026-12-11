//! Every limit and address the updater decides on, in one place.

use std::time::Duration;

/// The release pages every manifest link must stay under (design D2).
pub const RELEASES_URL: &str = "https://github.com/pilgrimagesoftware/Knot-App/releases/";

/// The feed: GitHub moves `latest/download` to each newly published release.
pub const FEED_URL: &str =
    "https://github.com/pilgrimagesoftware/Knot-App/releases/latest/download/latest.json";

/// The feed's detached minisign signature.
pub const FEED_SIGNATURE_URL: &str =
    "https://github.com/pilgrimagesoftware/Knot-App/releases/latest/download/latest.json.minisig";

/// The minisign public keys a manifest may be signed with: primary, then
/// backup (design D4). Base64, as the second line of a `minisign.pub` file.
///
/// TODO(tasks.md 0.1, 2.3): empty until the maintainer generates the release
/// keypairs. With no key, [`crate::Feed::check`] reports that no update
/// information is published and makes no request. Tests use the keys under
/// `tests/fixtures`, which must never be added here.
pub const PUBLIC_KEYS: &[&str] = &[];

/// The newest manifest schema this build understands. A newer one is a
/// failed check (`release-update-feed`: "Unknown schema version").
pub const SUPPORTED_SCHEMA: u64 = 1;

/// The largest manifest read, enforced while reading.
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

/// The largest signature file read. A minisign Ed25519 signature with its
/// comments is a few hundred bytes.
pub const MAX_SIGNATURE_BYTES: u64 = 4 * 1024;

/// The largest artifact a manifest may describe. The macOS archive is about
/// 60 MiB.
pub const MAX_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;

/// Redirects followed per request. Release assets redirect once, to
/// `objects.githubusercontent.com`; `latest/download` adds one more.
pub const MAX_REDIRECTS: usize = 5;

/// How long to wait for a connection.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// How long to wait for a response's status and headers.
pub const RESPONSE_TIMEOUT: Duration = Duration::from_secs(30);

/// The longest an archive download may take, body included. Sized for the
/// app archive on a slow link.
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_mins(30);

/// The longest a feed request (manifest or signature) may take, body
/// included. Both are a few KiB, so a feed that trickles is cut off long
/// before [`DOWNLOAD_TIMEOUT`] would.
pub const FEED_TIMEOUT: Duration = Duration::from_mins(1);

/// A verified manifest older than this is reported stale (design, Risks:
/// a feed can be frozen on an old release without breaking its signature).
pub const FEED_STALE_AFTER: time::Duration = time::Duration::days(60);

/// The characters of a GitHub Security Advisory ID's groups
/// (`GHSA-xxxx-xxxx-xxxx`).
pub(crate) const GHSA_ALPHABET: &str = "23456789cfghjmpqrvwx";

/// The only signature algorithm accepted: minisign's prehashed Ed25519
/// (`minisign -S` since 0.8). Legacy `Ed` signatures are refused (D3).
pub(crate) const SIGNATURE_ALGORITHM: &[u8; 2] = b"ED";

/// The only public key algorithm accepted: Ed25519. The crate's post-quantum
/// keys (`SL`) are not used (D3).
pub(crate) const KEY_ALGORITHM: &[u8; 2] = b"Ed";
