# /// script
# requires-python = ">=3.11"
# dependencies = ["cryptography>=44"]
# ///
"""Regenerates the minisign test fixtures for `knot-update`.

Run from this directory: `uv run generate.py`. Writes the same bytes every
time: the keys come from fixed seeds and Ed25519 signing is deterministic.

These keys are TEST KEYS ONLY. Their secret halves are the seeds below, so
anything they sign proves nothing. The release keys (tasks.md 0.1) are
generated offline with `minisign -G` and never appear in the repository.

Format (minisign, https://jedisct1.github.io/minisign/):
- public key: base64("Ed" || key_id[8] || ed25519_pk[32])
- signature file, four lines:
  untrusted comment: ...
  base64(alg[2] || key_id[8] || sig[64])   alg "ED" = prehashed (BLAKE2b-512
                                            of the file), "Ed" = legacy (raw)
  trusted comment: <text>
  base64(ed25519(sig[64] || <text>))       the global signature
"""

import base64
import hashlib
import json
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

HERE = Path(__file__).parent


def key(seed: int, key_id: bytes):
    secret = Ed25519PrivateKey.from_private_bytes(bytes([seed]) * 32)
    public = secret.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
    return secret, key_id, base64.b64encode(b"Ed" + key_id + public).decode()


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
    trusted, trusted_id, trusted_pub = key(0x11, bytes.fromhex("1111111111111111"))
    other, other_id, other_pub = key(0x22, bytes.fromhex("2222222222222222"))
    manifest = (json.dumps(MANIFEST, indent=2) + "\n").encode()

    (HERE / "test-key.pub").write_text(trusted_pub + "\n")
    (HERE / "other-key.pub").write_text(other_pub + "\n")
    (HERE / "latest.json").write_bytes(manifest)
    (HERE / "latest.json.minisig").write_text(sign(trusted, trusted_id, manifest))
    (HERE / "latest.json.other-key.minisig").write_text(sign(other, other_id, manifest))
    (HERE / "latest.json.legacy.minisig").write_text(sign(trusted, trusted_id, manifest, prehashed=False))


if __name__ == "__main__":
    main()
