//! Verify a downloaded release archive and stage its single binary next to the running one.

use super::Os;
use super::sums::MAX_ARCHIVE_BYTES;
use crate::RuntimeError;
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

/// Largest accepted size of the unpacked binary.
const MAX_BINARY_BYTES: u64 = 1024 * 1024 * 1024;

/// Size limits, a parameter so tests need no 200 MiB files.
#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub(super) archive: u64,
    pub(super) binary: u64,
}

/// Where the new binary is staged: `<exe dir>/.kas.new` (`.kas.new.exe` on Windows).
#[must_use]
pub fn staged_path(exe: &Path, os: Os) -> PathBuf {
    os.sibling(exe, ".kas.new")
}

/// Checks `archive` against `sha256` and stages the `kas` binary it holds as [`staged_path`].
///
/// The archive must be a `.zip` (Windows triple) or `.tar.gz` holding exactly one regular file,
/// `kas` (`kas.exe`), at its root: no `..`, absolute paths, links, devices or other entries.
/// The staged file is fsynced and, on unix, mode 0755. On any error nothing is left staged.
///
/// # Errors
/// Fails on a size or hash mismatch, unexpected archive content, or file-system errors.
pub fn stage_archive(
    archive: &Path,
    sha256: &str,
    triple: &str,
    exe: &Path,
) -> Result<PathBuf, RuntimeError> {
    let limits = Limits {
        archive: MAX_ARCHIVE_BYTES,
        binary: MAX_BINARY_BYTES,
    };
    stage_with(archive, sha256, Os::from_triple(triple), exe, limits)
}

pub(super) fn stage_with(
    archive: &Path,
    sha256: &str,
    os: Os,
    exe: &Path,
    limits: Limits,
) -> Result<PathBuf, RuntimeError> {
    check_hash(archive, sha256, limits.archive)?;
    let dest = staged_path(exe, os);
    let result = match os {
        Os::Unix => unpack_tar_gz(archive, os, &dest, limits.binary),
        Os::Windows => unpack_zip(archive, os, &dest, limits.binary),
    };
    if result.is_err() {
        let _ = fs::remove_file(&dest);
    }
    result.map(|()| dest)
}

fn io_err(context: &str) -> impl FnOnce(io::Error) -> RuntimeError + '_ {
    move |source| RuntimeError::io(context, source)
}

fn check_hash(archive: &Path, expected: &str, max: u64) -> Result<(), RuntimeError> {
    let mut file = File::open(archive).map_err(io_err("open update archive"))?;
    let size = file
        .metadata()
        .map_err(io_err("stat update archive"))?
        .len();
    if size > max {
        return Err(RuntimeError::message("update archive is too large"));
    }
    let mut hasher = Sha256::new();
    let mut reader = (&mut file).take(max + 1);
    let mut buffer = [0_u8; 8 * 1024];
    let mut copied = 0_u64;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(io_err("read update archive"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        copied += read as u64;
    }
    if copied > max || !hex::encode(hasher.finalize()).eq_ignore_ascii_case(expected) {
        return Err(RuntimeError::message(
            "update archive hash does not match SHA256SUMS",
        ));
    }
    Ok(())
}

/// True for exactly the root file name `want` (a leading `./` is tolerated).
fn is_root_file(name: &Path, want: &str) -> bool {
    let mut parts = name.components().filter(|part| *part != Component::CurDir);
    matches!(parts.next(), Some(Component::Normal(part)) if part == want) && parts.next().is_none()
}

fn unexpected(what: &str) -> RuntimeError {
    RuntimeError::message(format!("unexpected update archive content: {what}"))
}

fn unpack_tar_gz(archive: &Path, os: Os, dest: &Path, max: u64) -> Result<(), RuntimeError> {
    let file = File::open(archive).map_err(io_err("open update archive"))?;
    let mut tar = tar::Archive::new(GzDecoder::new(file));
    let mut seen = false;
    for entry in tar.entries().map_err(io_err("read update archive"))? {
        let mut entry = entry.map_err(io_err("read update archive entry"))?;
        let path = entry
            .path()
            .map_err(io_err("read update archive entry"))?
            .into_owned();
        if seen {
            return Err(unexpected("more than one entry"));
        }
        if !entry.header().entry_type().is_file() {
            return Err(unexpected("not a regular file"));
        }
        if !is_root_file(&path, os.exe_name()) {
            return Err(unexpected("name or location"));
        }
        write_staged(&mut entry, dest, max)?;
        seen = true;
    }
    seen.then_some(()).ok_or_else(|| unexpected("no binary"))
}

fn unpack_zip(archive: &Path, os: Os, dest: &Path, max: u64) -> Result<(), RuntimeError> {
    let file = File::open(archive).map_err(io_err("open update archive"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|err| RuntimeError::message(format!("read update archive: {err}")))?;
    if zip.len() != 1 {
        return Err(unexpected("expected exactly one entry"));
    }
    let mut entry = zip
        .by_index(0)
        .map_err(|err| RuntimeError::message(format!("read update archive: {err}")))?;
    let name = entry
        .name()
        .map_err(|err| RuntimeError::message(format!("read update archive: {err}")))?
        .into_owned();
    if entry.encrypted() || !entry.is_file() || entry.is_symlink() {
        return Err(unexpected("not a regular file"));
    }
    if !is_root_file(Path::new(&name), os.exe_name()) {
        return Err(unexpected("name or location"));
    }
    write_staged(&mut entry, dest, max)
}

/// Writes `reader` (at most `max` bytes) to `dest`, fsyncs it and makes it executable.
fn write_staged(reader: &mut impl Read, dest: &Path, max: u64) -> Result<(), RuntimeError> {
    let mut out = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(dest)
        .map_err(io_err("create staged binary"))?;
    let copied =
        io::copy(&mut reader.take(max + 1), &mut out).map_err(io_err("write staged binary"))?;
    if copied > max {
        return Err(RuntimeError::message("unpacked binary is too large"));
    }
    out.sync_all().map_err(io_err("sync staged binary"))?;
    make_executable(&out)
}

#[cfg(unix)]
fn make_executable(file: &File) -> Result<(), RuntimeError> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(0o755))
        .map_err(io_err("set staged binary mode"))
}

#[cfg(not(unix))]
fn make_executable(_file: &File) -> Result<(), RuntimeError> {
    Ok(())
}
