//! Replace the running binary with the staged one, keep exactly one previous copy, roll back.

use super::Os;
use super::unpack::staged_path;
use crate::RuntimeError;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A swap lock older than this is taken over (its owner crashed).
pub const LOCK_STALE_AFTER: Duration = Duration::from_mins(10);
const LOCK_NAME: &str = ".kas-update.lock";
const NOT_WRITABLE: &str = "the folder of the kas binary is not writable: update with your package manager or re-run the install script";

fn io_err(context: &'static str) -> impl FnOnce(io::Error) -> RuntimeError {
    move |source| RuntimeError::io(context, source)
}

/// Follows symlinks, so a daemon started through a link swaps the real file.
///
/// # Errors
/// Fails when the path does not exist.
pub fn resolve_exe(exe: &Path) -> Result<PathBuf, RuntimeError> {
    fs::canonicalize(exe).map_err(io_err("resolve the kas binary path"))
}

/// Path of the single previous binary: `kas.prev` (`kas.prev.exe` on Windows).
#[must_use]
pub fn previous_path(exe: &Path, os: Os) -> PathBuf {
    os.sibling(exe, "kas.prev")
}

fn bad_path(exe: &Path, os: Os) -> PathBuf {
    os.sibling(exe, "kas.bad")
}

/// Checks that the folder of `exe` accepts new files.
///
/// # Errors
/// Returns the text to show the user when it does not.
pub fn can_install(exe: &Path) -> Result<(), String> {
    let dir = resolve_exe(exe)
        .ok()
        .and_then(|real| real.parent().map(Path::to_path_buf))
        .ok_or_else(|| NOT_WRITABLE.to_owned())?;
    let probe = dir.join(format!(".kas-write-test-{}", std::process::id()));
    let created = OpenOptions::new().write(true).create_new(true).open(&probe);
    let _ = fs::remove_file(&probe);
    created.map(drop).map_err(|_| NOT_WRITABLE.to_owned())
}

/// Serializes swaps of one binary across daemons: `<exe dir>/.kas-update.lock`, removed on drop.
#[derive(Debug)]
pub struct UpdateLock {
    path: PathBuf,
}

impl UpdateLock {
    /// Takes the lock in `dir`; a lock older than [`LOCK_STALE_AFTER`] is replaced.
    ///
    /// # Errors
    /// Fails when another live update holds the lock, or on file-system errors.
    pub fn acquire(dir: &Path) -> Result<Self, RuntimeError> {
        Self::acquire_with(dir, LOCK_STALE_AFTER)
    }

    pub(super) fn acquire_with(dir: &Path, stale_after: Duration) -> Result<Self, RuntimeError> {
        let path = dir.join(LOCK_NAME);
        for _ in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let _ = writeln!(file, "{}", std::process::id());
                    return Ok(Self { path });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    if !is_stale(&path, stale_after) {
                        return Err(RuntimeError::message("another update is in progress"));
                    }
                    let _ = fs::remove_file(&path);
                }
                Err(error) => return Err(RuntimeError::io("create the update lock", error)),
            }
        }
        Err(RuntimeError::message("another update is in progress"))
    }
}

fn is_stale(path: &Path, stale_after: Duration) -> bool {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age > stale_after)
}

impl Drop for UpdateLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn dir_of(exe: &Path) -> Result<&Path, RuntimeError> {
    exe.parent()
        .ok_or_else(|| RuntimeError::message("the kas binary has no folder"))
}

/// Puts the staged binary in place of `exe`, keeping the old one as the previous copy.
///
/// Unix: copy `exe` to `kas.prev`, then atomically rename the staged file over `exe`.
/// Windows: delete an old `kas.prev.exe`, rename `exe` to it, then rename the staged file in.
/// A lock file serializes concurrent swaps. On failure the original `exe` is still in place.
///
/// # Errors
/// Fails when the staged file is missing, the lock is held, or a file operation fails.
pub fn swap(exe: &Path, os: Os) -> Result<(), RuntimeError> {
    let exe = resolve_exe(exe)?;
    let _lock = UpdateLock::acquire(dir_of(&exe)?)?;
    let staged = staged_path(&exe, os);
    if !staged.is_file() {
        return Err(RuntimeError::message("no staged update to install"));
    }
    let prev = previous_path(&exe, os);
    match os {
        Os::Unix => {
            fs::copy(&exe, &prev).map_err(io_err("keep the previous binary"))?;
            fs::rename(&staged, &exe).map_err(io_err("install the new binary"))
        }
        Os::Windows => {
            if prev.exists() {
                fs::remove_file(&prev).map_err(io_err("remove the older previous binary"))?;
            }
            fs::rename(&exe, &prev).map_err(io_err("keep the previous binary"))?;
            fs::rename(&staged, &exe).map_err(|source| {
                let _ = fs::rename(&prev, &exe);
                RuntimeError::io("install the new binary", source)
            })
        }
    }
}

/// Puts the previous binary back as `exe`.
///
/// Windows: the bad binary is first renamed to `kas.bad.exe`; [`cleanup_after_start`] deletes it.
///
/// # Errors
/// Fails when there is no previous binary, the lock is held, or a file operation fails.
pub fn rollback(exe: &Path, os: Os) -> Result<(), RuntimeError> {
    let exe = resolve_exe(exe)?;
    let _lock = UpdateLock::acquire(dir_of(&exe)?)?;
    let prev = previous_path(&exe, os);
    if !prev.is_file() {
        return Err(RuntimeError::message(
            "there is no previous binary to roll back to",
        ));
    }
    if os == Os::Windows {
        let bad = bad_path(&exe, os);
        let _ = fs::remove_file(&bad);
        fs::rename(&exe, &bad).map_err(io_err("move the bad binary aside"))?;
        return fs::rename(&prev, &exe).map_err(|source| {
            let _ = fs::rename(&bad, &exe);
            RuntimeError::io("restore the previous binary", source)
        });
    }
    fs::rename(&prev, &exe).map_err(io_err("restore the previous binary"))
}

/// Deletes what a Windows rollback left behind (`kas.bad.exe`). Best effort; call at start.
pub fn cleanup_after_start(exe: &Path) {
    if let Ok(exe) = resolve_exe(exe) {
        let _ = fs::remove_file(bad_path(&exe, Os::Windows));
    }
}
