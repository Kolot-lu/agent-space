//! Stable SHA-256 of a skill folder: relative paths plus file bytes.

use super::copy::{runtime, walk_files};
use kas_app::AppResult;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

/// Hex SHA-256 over sorted relative paths and file bytes, skipping `.git/`.
pub(super) fn folder_digest(dir: &Path) -> AppResult<String> {
    let mut hasher = Sha256::new();
    for (rel, path) in walk_files(dir)? {
        hasher.update(rel.as_bytes());
        hasher.update([0]);
        let bytes = fs::read(&path).map_err(|err| runtime("read skill for digest", &err))?;
        hasher.update(&bytes);
        hasher.update([0]);
    }
    Ok(hex::encode(hasher.finalize()))
}
