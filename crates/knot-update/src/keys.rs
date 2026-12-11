//! The public keys a manifest may be signed with, and signature checks
//! against them (design D3).
//!
//! Only Ed25519 keys and prehashed Ed25519 signatures (`ED`, what
//! `minisign -S` writes since 0.8) are accepted. Both algorithm tags are
//! checked here as well as inside `minisign-verify`, so a key or signature of
//! another kind is refused before it reaches the verifier.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign_verify::{Error as MinisignError, PublicKey, Signature};

use crate::consts::{KEY_ALGORITHM, PUBLIC_KEYS, SIGNATURE_ALGORITHM};
use crate::error::{Result, UpdateError};

/// The keys this build trusts: the built-in ones ([`Self::builtin`]), or a
/// test's.
#[derive(Debug, Clone)]
pub struct TrustedKeys(Vec<PublicKey>);

impl TrustedKeys {
    /// The keys built into this build, [`PUBLIC_KEYS`]. Empty until the
    /// release keys exist (tasks.md 0.1).
    ///
    /// # Errors
    ///
    /// [`UpdateError::InvalidKey`] if a built-in key doesn't parse, which a
    /// test catches before a release.
    pub fn builtin() -> Result<Self> {
        Self::from_base64(PUBLIC_KEYS)
    }

    /// Keys from the base64 second line of `minisign.pub` files.
    ///
    /// # Errors
    ///
    /// [`UpdateError::InvalidKey`] for a key that isn't minisign Ed25519.
    pub fn from_base64(keys: &[&str]) -> Result<Self> {
        keys.iter()
            .map(|key| parse_key(key))
            .collect::<Result<_>>()
            .map(Self)
    }

    /// Whether there is no key, so nothing can verify.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Checks `signature` (a `.minisig` file's text) over `data`.
    ///
    /// # Errors
    ///
    /// [`UpdateError::UnknownKey`] when no trusted key made the signature;
    /// [`UpdateError::BadSignature`] when it is malformed, not prehashed
    /// Ed25519, or doesn't verify.
    pub fn verify(&self, data: &[u8], signature: &str) -> Result<()> {
        if algorithm(signature.lines().nth(1).unwrap_or_default()) != Some(*SIGNATURE_ALGORITHM) {
            return Err(UpdateError::BadSignature);
        }
        let signature = Signature::decode(signature).map_err(|_| UpdateError::BadSignature)?;
        for key in &self.0 {
            match key.verify(data, &signature, false) {
                Ok(()) => return Ok(()),
                // Another key's signature: try the next one.
                Err(MinisignError::UnexpectedKeyId) => {}
                Err(_) => return Err(UpdateError::BadSignature),
            }
        }
        Err(UpdateError::UnknownKey)
    }
}

fn parse_key(key: &str) -> Result<PublicKey> {
    if algorithm(key) != Some(*KEY_ALGORITHM) {
        return Err(UpdateError::InvalidKey);
    }
    PublicKey::from_base64(key).map_err(|_| UpdateError::InvalidKey)
}

/// The two-byte algorithm tag that starts a minisign key or signature line.
fn algorithm(base64: &str) -> Option<[u8; 2]> {
    let bytes = STANDARD.decode(base64.trim()).ok()?;
    bytes.first_chunk::<2>().copied()
}

#[cfg(test)]
#[path = "keys/tests.rs"]
mod tests;
