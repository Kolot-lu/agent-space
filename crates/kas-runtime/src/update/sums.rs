//! The signed release feed: check the Ed25519 signature of `SHA256SUMS` and pick our archive.

use super::{Os, Version};
use crate::RuntimeError;
use ed25519_dalek::{Signature, VerifyingKey};

/// Largest accepted `SHA256SUMS` file.
pub const MAX_SUMS_BYTES: usize = 64 * 1024;
/// Exact length of a raw Ed25519 signature file (`SHA256SUMS.sig`).
pub const MAX_SIGNATURE_BYTES: usize = 64;
/// Largest accepted release archive.
pub const MAX_ARCHIVE_BYTES: u64 = 200 * 1024 * 1024;

/// One archive line of `SHA256SUMS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseFile {
    /// Version in the file name.
    pub version: Version,
    /// File name, `kas-<version>-<triple>.<ext>`.
    pub name: String,
    /// Lowercase hex SHA-256 of the archive.
    pub sha256: String,
}

/// Checks that `signature` is a valid Ed25519 signature of the exact `sums` bytes by any of `keys`.
///
/// An all-zero key (the development placeholder) never matches.
///
/// # Errors
/// Fails on oversize input, a signature that is not 64 bytes, or when no key matches.
pub fn verify_signature(
    sums: &[u8],
    signature: &[u8],
    keys: &[[u8; 32]],
) -> Result<(), RuntimeError> {
    if sums.len() > MAX_SUMS_BYTES {
        return Err(RuntimeError::message("SHA256SUMS is too large"));
    }
    let raw: &[u8; MAX_SIGNATURE_BYTES] = signature
        .try_into()
        .map_err(|_| RuntimeError::message("signature must be exactly 64 bytes"))?;
    let signature = Signature::from_bytes(raw);
    let matches = keys
        .iter()
        .filter(|key| key.iter().any(|byte| *byte != 0))
        .filter_map(|key| VerifyingKey::from_bytes(key).ok())
        .any(|key| key.verify_strict(sums, &signature).is_ok());
    if matches {
        Ok(())
    } else {
        Err(RuntimeError::message(
            "SHA256SUMS signature does not match any update key",
        ))
    }
}

/// Finds the highest-version `kas-<version>-<triple>.<ext>` line for `triple`.
///
/// The name rule is strict: `kas-` then a plain `MAJOR.MINOR.PATCH`, so `kas-app-…` and names
/// of other triples that merely end the same way never match. `.zip` for a Windows triple,
/// `.tar.gz` otherwise. Lines with a malformed hash are skipped.
#[must_use]
pub fn pick_archive(sums: &str, triple: &str) -> Option<ReleaseFile> {
    let suffix = format!("-{triple}.{}", Os::from_triple(triple).archive_ext());
    sums.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let (hash, name) = (fields.next()?, fields.next()?);
            let name = name.strip_prefix('*').unwrap_or(name);
            let text = name.strip_prefix("kas-")?.strip_suffix(&suffix)?;
            let valid_hash = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
            let version = Version::parse(text).ok().filter(|_| valid_hash)?;
            Some(ReleaseFile {
                version,
                name: name.to_owned(),
                sha256: hash.to_ascii_lowercase(),
            })
        })
        .max_by_key(|file| file.version)
}
