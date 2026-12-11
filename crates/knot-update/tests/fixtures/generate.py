# /// script
# requires-python = ">=3.11"
# ///
"""Regenerates the minisign test fixtures for `knot-update`.

Run from this directory: `uv run generate.py`. Needs minisign 2 on PATH
(`brew install minisign`), the version the release workflow pins.

Every key pair is made fresh by `minisign -G` in a temporary folder and
deleted with it, so no secret key is kept anywhere and each run writes new
keys and signatures: commit every output file together. These are TEST KEYS
ONLY. The release keys (tasks.md 0.1) are generated offline and never appear
in the repository.

Release signatures are SLH-DSA-SHA2-128s (minisign 2, algorithm `SL`), the
only kind the updater accepts (design D3). The Ed25519 fixtures exist to be
refused: an `Ed` key, a prehashed `ED` signature and a legacy `Ed` one.

Format (minisign, https://jedisct1.github.io/minisign/):
- public key: base64(alg[2] || key_id[8] || pk[32]), `SL` or `Ed`
- signature file, four lines:
  untrusted comment: ...
  base64(alg[2] || key_id[8] || sig)       `SL` (7856-byte SLH-DSA sig),
                                            `ED` prehashed Ed25519, `Ed` legacy
  trusted comment: <text>
  base64(global signature over sig || <text>)
"""

import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).parent
TRUSTED_COMMENT = "timestamp:0\tfile:latest.json"
UNTRUSTED_COMMENT = "knot-update test key - not a release key"


def new_key(work: Path, name: str, ed25519: bool = False) -> Path:
    """Writes a fresh key pair's public key to `<name>.pub` here; returns the
    secret key file, which lives only in `work`."""
    secret, public = work / f"{name}.key", work / f"{name}.pub"
    subprocess.run(["minisign", "-G", "-W", "-s", secret, "-p", public]
                   + (["-E"] if ed25519 else []),
                   check=True, capture_output=True)
    (HERE / f"{name}.pub").write_text(public.read_text().splitlines()[1] + "\n")
    return secret


def sign(secret: Path, out: str, legacy: bool = False) -> None:
    subprocess.run(["minisign", "-S", "-s", secret, "-m", HERE / "latest.json",
                    "-x", HERE / out, "-c", UNTRUSTED_COMMENT, "-t", TRUSTED_COMMENT]
                   + (["-l"] if legacy else []),
                   check=True, capture_output=True)


MANIFEST = {
    "schema": 1,
    "version": "1.47.0",
    "pub_date": "2026-12-15T17:00:00Z",
    "notes_url": "https://github.com/pilgrimagesoftware/Knot-App/releases/tag/v1.47.0",
    "security": {"advisories": [{"id": "GHSA-2c4v-9wx8-q3mp", "fixed_in": "1.46.2"}]},
    "platforms": {
        "darwin-aarch64": {
            "url": "https://github.com/pilgrimagesoftware/Knot-App/releases/download/v1.47.0/Knot_1.47.0_aarch64.app.tar.gz",
            "size": 11,
            "sha256": hashlib.sha256(b"hello knot\n").hexdigest(),
        },
        "linux-x86_64": {
            "url": "https://github.com/pilgrimagesoftware/Knot-App/releases/download/v1.47.0/knot-1.47.0-x86_64-linux.tar.gz",
            "size": 11,
            "sha256": hashlib.sha256(b"hello knot\n").hexdigest(),
        },
        "windows-x86_64": {
            "url": "https://github.com/pilgrimagesoftware/Knot-App/releases/download/v1.47.0/knot-1.47.0-x86_64-windows.zip",
            "size": 11,
            "sha256": hashlib.sha256(b"hello knot\n").hexdigest(),
        },
    },
}


def main() -> None:
    (HERE / "latest.json").write_bytes((json.dumps(MANIFEST, indent=2) + "\n").encode())
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        sign(new_key(work, "test-key"), "latest.json.minisig")
        sign(new_key(work, "other-key"), "latest.json.other-key.minisig")
        ed25519 = new_key(work, "ed25519-key", ed25519=True)
        sign(ed25519, "latest.json.ed25519.minisig")
        sign(ed25519, "latest.json.legacy.minisig", legacy=True)


if __name__ == "__main__":
    main()
