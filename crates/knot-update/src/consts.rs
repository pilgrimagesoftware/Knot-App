//! Every limit and address the updater decides on, in one place.

use std::time::Duration;

/// The release pages every manifest link must stay under (design D2).
pub const RELEASES_URL: &str = "https://github.com/pilgrimagesoftware/Knot-App/releases/";

/// Where a release's assets are downloaded from, under [`RELEASES_URL`]:
/// `download/v<version>/<file name>`. `make-feed` builds every artifact URL
/// this way, and the signing job (tasks.md 2.4) refuses any other.
pub const RELEASE_ASSETS_PATH: &str = "download/";

/// The `platforms` key of each release build ([`crate::platform::current`]).
pub const PLATFORM_DARWIN_AARCH64: &str = "darwin-aarch64";
pub const PLATFORM_LINUX_X86_64: &str = "linux-x86_64";
pub const PLATFORM_WINDOWS_X86_64: &str = "windows-x86_64";

/// The `platforms` keys a manifest may carry.
pub const PLATFORM_KEYS: &[&str] = &[PLATFORM_DARWIN_AARCH64,
                                     PLATFORM_LINUX_X86_64,
                                     PLATFORM_WINDOWS_X86_64];

/// The feed: GitHub moves `latest/download` to each newly published release.
pub const FEED_URL: &str =
    "https://github.com/pilgrimagesoftware/Knot-App/releases/latest/download/latest.json";

/// The feed's detached minisign signature.
pub const FEED_SIGNATURE_URL: &str =
    "https://github.com/pilgrimagesoftware/Knot-App/releases/latest/download/latest.json.minisig";

/// The minisign public keys a manifest may be signed with: primary, then
/// backup (design D4). Base64, as the second line of a `minisign.pub` file.
///
/// SLH-DSA keys (minisign 2, `SL`), IDs `3EB65D747982B246` (primary) and
/// `594D5BE8295D73F6` (backup), published on issue #9. Tests use the keys
/// under `tests/fixtures`, which must never be added here.
pub const PUBLIC_KEYS: &[&str] = &["U0xGsoJ5dF22Pu8pLKCIvWGOJaAkp74jFJDb1ICmmjcREO3TQRSaGC4V",
                                   "U0z2c10p6FtNWaz3VWbNEGRmjq0jIBnvQPaJEgY/A4/2d4iNHza7hsTv"];

/// The newest manifest schema this build understands. A newer one is a
/// failed check (`release-update-feed`: "Unknown schema version").
pub const SUPPORTED_SCHEMA: u64 = 1;

/// The largest manifest read, enforced while reading.
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

/// The largest signature file read. A minisign SLH-DSA signature with its
/// comments is about 10.6 KB (a 7856-byte signature, base64-encoded).
pub const MAX_SIGNATURE_BYTES: u64 = 16 * 1024;

/// The read buffer for hashing an artifact, downloading or building the
/// feed. Large enough that a 60 MiB archive is a few thousand reads, small
/// enough to stay off the heap's large-allocation path.
pub(crate) const CHUNK: usize = 64 * 1024;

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

/// The most an app archive may unpack to. The archive itself is capped at
/// [`MAX_ARTIFACT_BYTES`]; this caps what it expands into.
pub const MAX_UNPACKED_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// The staging folder's name, after the bundle's: `.Knot.app.update-<version>`
/// beside `Knot.app` (D6 step 2).
pub const STAGING_INFIX: &str = ".update-";

/// The archive's file name inside the staging folder.
pub const STAGED_ARCHIVE: &str = "update.tar.gz";

/// The verified manifest and its signature, kept in the staging folder so
/// the replace helper can verify the archive again itself (D6 step 6).
pub const STAGED_MANIFEST: &str = "latest.json";
pub const STAGED_SIGNATURE: &str = "latest.json.minisig";

/// The folder, inside the staging folder, an archive is unpacked into. It's
/// created fresh each time (mode 0700) and refused if anything is there.
pub const UNPACKED_DIR: &str = "unpacked";

/// Where the replace helper moves the old bundle while the new one goes in:
/// `.Knot.app.previous` beside it.
pub const PREVIOUS_SUFFIX: &str = ".previous";

/// How long the replace helper waits for the quitting copy to exit.
pub const FINISH_WAIT: Duration = Duration::from_secs(30);

/// How often the replace helper looks for the quitting copy.
pub const FINISH_POLL: Duration = Duration::from_millis(100);

/// The replace helper's report, in Knot's data folder; read and removed by
/// the next launch.
pub const UPDATE_RESULT_FILE: &str = "update-result.json";

/// Where the report is written before it's renamed to
/// [`UPDATE_RESULT_FILE`]. Found on its own, it means the helper stopped
/// mid-write.
pub const UPDATE_RESULT_TEMP_FILE: &str = "update-result.json.tmp";

/// The command line that starts the replace helper (D6 step 6).
pub const FINISH_UPDATE_ARG: &str = "--finish-update";
pub const WAIT_PID_ARG: &str = "--wait-pid";
pub const VERSION_ARG: &str = "--version";

/// `codesign`, by absolute path so `PATH` can't substitute it.
pub const CODESIGN: &str = "/usr/bin/codesign";

/// The characters of a GitHub Security Advisory ID's groups
/// (`GHSA-xxxx-xxxx-xxxx`).
pub(crate) const GHSA_ALPHABET: &str = "23456789cfghjmpqrvwx";

/// The only signature algorithm accepted: SLH-DSA-SHA2-128s, what minisign 2
/// writes by default. Ed25519 signatures, prehashed (`ED`) or legacy (`Ed`),
/// are refused (D3).
pub(crate) const SIGNATURE_ALGORITHM: &[u8; 2] = b"SL";

/// The only public key algorithm accepted: SLH-DSA-SHA2-128s. Ed25519 keys
/// (`Ed`) are refused (D3).
pub(crate) const KEY_ALGORITHM: &[u8; 2] = b"SL";
