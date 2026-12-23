//! SHA-256 of a file, read in blocks.

use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

/// Block size for hashing: files are never read whole.
const HASH_BLOCK_BYTES: usize = 1 << 20;

/// Hashes the file in 1 MiB blocks and returns lowercase hex.
pub(crate) fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut block = vec![0u8; HASH_BLOCK_BYTES];
    loop {
        let read = file.read(&mut block).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&block[..read]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::hash_file;
    use std::path::Path;

    #[test]
    fn hash_file_matches_known_digest() -> Result<(), String> {
        let path =
            std::env::temp_dir().join(format!("kas-folder-picker-hash-{}.txt", std::process::id()));
        std::fs::write(&path, b"abc").map_err(|error| error.to_string())?;
        let digest = hash_file(&path);
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
        assert_eq!(
            digest?,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        Ok(())
    }

    #[test]
    fn hash_file_reports_missing_file() {
        assert!(hash_file(Path::new("/nonexistent/kas-missing")).is_err());
    }
}
