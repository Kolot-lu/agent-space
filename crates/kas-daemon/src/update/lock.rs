//! Marks a data directory as held by a running daemon, so an offline `kas update` can tell.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

/// File name under the data directory.
pub const LOCK_FILE: &str = "daemon.lock";

/// An advisory lock on `daemon.lock`, held for as long as the value lives. The OS releases it
/// when the process ends, so a crashed daemon never leaves the directory locked.
#[derive(Debug)]
pub struct DataDirLock {
    _file: File,
}

impl DataDirLock {
    /// Takes the lock; `Ok(None)` when another process holds it.
    ///
    /// # Errors
    /// The lock file could not be created or locked for another reason.
    pub fn acquire(data_dir: &Path) -> io::Result<Option<Self>> {
        std::fs::create_dir_all(data_dir)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(data_dir.join(LOCK_FILE))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(err)) => Err(err),
        }
    }
}
