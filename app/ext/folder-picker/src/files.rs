//! File helpers behind the chunked transfer: size, read/write at an offset, rename, remove.
//! Everything blocking runs through [`off_thread`].

use base64::{Engine, engine::general_purpose::STANDARD};
use nsh_core::prelude::blocking;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

/// The most one chunk read returns.
const MAX_CHUNK_BYTES: u64 = 1 << 20;

/// Runs blocking `work` on a blocking thread; a stopped thread becomes an error string.
pub(crate) async fn off_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    match blocking(work).await {
        Ok(result) => result,
        Err(error) => Err(error.to_string()),
    }
}

fn to_u64(value: f64) -> Result<u64, String> {
    if value.is_finite() && value >= 0.0 && value.fract() == 0.0 && value <= 9_007_199_254_740_991.0
    {
        Ok(value as u64)
    } else {
        Err("offset or length is not a whole non-negative number".into())
    }
}

/// Size of the file in bytes.
pub(crate) fn file_len(path: &Path) -> Result<u64, String> {
    std::fs::metadata(path)
        .map(|meta| meta.len())
        .map_err(|error| error.to_string())
}

/// Reads at most 1 MiB at `offset` (short at the end of the file), as base64.
pub(crate) fn read_chunk(path: &Path, offset: f64, len: f64) -> Result<String, String> {
    let (offset, len) = (to_u64(offset)?, to_u64(len)?);
    if len > MAX_CHUNK_BYTES {
        return Err("chunk is larger than 1 MiB".into());
    }
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(len)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(STANDARD.encode(bytes))
}

/// Writes base64 `data` at `offset`, creating the file; existing content is kept.
pub(crate) fn write_chunk(path: &Path, offset: f64, data: &str) -> Result<(), String> {
    let offset = to_u64(offset)?;
    let bytes = STANDARD.decode(data).map_err(|error| error.to_string())?;
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|error| error.to_string())?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| error.to_string())?;
    file.write_all(&bytes).map_err(|error| error.to_string())
}

/// Moves `from` to `to`, replacing an existing file.
pub(crate) fn rename(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::rename(from, to).map_err(|error| error.to_string())
}

/// Deletes the file; a missing file is fine.
pub(crate) fn remove_if_exists(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{file_len, read_chunk, remove_if_exists, rename, write_chunk};
    use base64::{Engine, engine::general_purpose::STANDARD};
    use std::path::{Path, PathBuf};

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("kas-folder-picker-{tag}-{}", std::process::id()))
    }

    fn b64(text: &str) -> String {
        STANDARD.encode(text)
    }

    fn read_text(path: &Path, offset: f64, len: f64) -> Result<Vec<u8>, String> {
        STANDARD
            .decode(read_chunk(path, offset, len)?)
            .map_err(|error| error.to_string())
    }

    #[test]
    fn write_then_read_chunks_at_offsets() -> Result<(), String> {
        let path = temp_path("chunks");
        write_chunk(&path, 4.0, &b64("efgh"))?;
        write_chunk(&path, 0.0, &b64("abcd"))?;
        assert_eq!(file_len(&path)?, 8);
        assert_eq!(read_text(&path, 2.0, 4.0)?, b"cdef");
        assert_eq!(read_text(&path, 6.0, 10.0)?, b"gh");
        assert!(read_text(&path, 100.0, 4.0)?.is_empty());
        assert!(read_chunk(&path, 0.0, f64::from(1 << 20) + 1.0).is_err());
        assert!(read_chunk(&path, -1.0, 4.0).is_err());
        // a later write inside the file does not truncate it
        write_chunk(&path, 0.0, &b64("AB"))?;
        assert_eq!(read_text(&path, 0.0, 8.0)?, b"ABcdefgh");
        assert!(write_chunk(&path, 0.0, "a$b").is_err());
        remove_if_exists(&path)
    }

    #[test]
    fn rename_and_remove_files() -> Result<(), String> {
        let (from, to) = (temp_path("from"), temp_path("to"));
        write_chunk(&from, 0.0, &b64("x"))?;
        write_chunk(&to, 0.0, &b64("old"))?;
        rename(&from, &to)?;
        assert_eq!(read_text(&to, 0.0, 8.0)?, b"x");
        remove_if_exists(&to)?;
        remove_if_exists(&to)?;
        assert!(file_len(&to).is_err());
        Ok(())
    }
}
