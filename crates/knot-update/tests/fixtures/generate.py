# /// script
# requires-python = ">=3.11"
# dependencies = ["cryptography>=44"]
# ///
"""Regenerates the minisign test fixtures for `knot-update`.

Run from this directory: `uv run generate.py`. Needs minisign 2 on PATH
(`brew install minisign`), the version the release workflow pins.

Release signatures are SLH-DSA-SHA2-128s (minisign 2, algorithm `SL`), the
only kind the updater accepts (design D3). Those fixtures come from
`minisign` itself, with key pairs made fresh in a temporary folder on every
run and deleted after, so each run writes new keys and signatures: commit
every output file together. No secret key is kept.

The Ed25519 fixtures exist to be refused. They come from fixed seeds below,
so they're TEST KEYS ONLY and anything they sign proves nothing. The release
keys (tasks.md 0.1) are generated offline and never appear in the repository.

Format (minisign, https://jedisct1.github.io/minisign/):
- public key: base64(alg[2] || key_id[8] || pk), `SL` with a 32-byte
  SLH-DSA key, `Ed` with a 32-byte Ed25519 key
- signature file, four lines:
  untrusted comment: ...
  base64(alg[2] || key_id[8] || sig)       `SL` (7856-byte SLH-DSA sig),
                                            `ED` prehashed Ed25519, `Ed` legacy
  trusted comment: <text>
  base64(global signature over sig || <text>)
"""

import base64
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

HERE = Path(__file__).parent


def key(seed: int, key_id: bytes):
    secret = Ed25519PrivateKey.from_private_bytes(bytes([seed]) * 32)
    public = secret.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
    return secret, key_id, base64.b64encode(b"Ed" + key_id + public).decode()


TRUSTED_COMMENT = "timestamp:0\tfile:latest.json"
UNTRUSTED_COMMENT = "knot-update test key - not a release key"


def slh_dsa_key(work: Path, name: str) -> tuple[Path, str]:
    """A fresh minisign 2 SLH-DSA key pair: (secret key file, public key)."""
    secret, public = work / f"{name}.key", work / f"{name}.pub"
    subprocess.run(["minisign", "-G", "-W", "-s", secret, "-p", public],
                   check=True, capture_output=True)
    return secret, public.read_text().splitlines()[1]


def slh_dsa_sign(secret: Path, data_file: Path, out: Path) -> None:
    subprocess.run(["minisign", "-S", "-s", secret, "-m", data_file, "-x", out,
                    "-c", UNTRUSTED_COMMENT, "-t", TRUSTED_COMMENT],
                   check=True, capture_output=True)


def sign(secret, key_id: bytes, data: bytes, prehashed: bool = True) -> str:
    message = hashlib.blake2b(data, digest_size=64).digest() if prehashed else data
    signature = secret.sign(message)
    alg = b"ED" if prehashed else b"Ed"
    trusted = "timestamp:0\tfile:latest.json\thashed" if prehashed else "timestamp:0\tfile:latest.json"
    global_signature = secret.sign(signature + trusted.encode())
    return "\n".join([
        "untrusted comment: knot-update test key - not a release key",
        base64.b64encode(alg + key_id + signature).decode(),
        f"trusted comment: {trusted}",
        base64.b64encode(global_signature).decode(),
        "",
    ])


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
    manifest = (json.dumps(MANIFEST, indent=2) + "\n").encode()
    (HERE / "latest.json").write_bytes(manifest)

    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        for name, out in [("test-key", "latest.json.minisig"),
                          ("other-key", "latest.json.other-key.minisig")]:
            secret, public = slh_dsa_key(work, name)
            (HERE / f"{name}.pub").write_text(public + "\n")
            slh_dsa_sign(secret, HERE / "latest.json", HERE / out)

    # Ed25519, all refused: the key, and its prehashed and legacy signatures.
    ed, ed_id, ed_pub = key(0x11, bytes.fromhex("1111111111111111"))
    (HERE / "ed25519-key.pub").write_text(ed_pub + "\n")
    (HERE / "latest.json.ed25519.minisig").write_text(sign(ed, ed_id, manifest))
    (HERE / "latest.json.legacy.minisig").write_text(sign(ed, ed_id, manifest, prehashed=False))


if __name__ == "__main__":
    main()
