//! Archive names, packing and hashing for release files.

use crate::run::{Error, run_command};
use std::fs;
use std::path::Path;
use std::process::Command;

const STEP: &str = "dist";

/// Failure of the dist step with a readable message.
pub(super) fn fail(message: impl Into<String>) -> Error {
    Error::InProcess {
        step: STEP.to_owned(),
        message: message.into(),
    }
}

/// I/O failure of the dist step.
pub(super) fn io_error(source: std::io::Error) -> Error {
    Error::Io {
        step: STEP.to_owned(),
        source,
    }
}

fn is_windows(triple: &str) -> bool {
    triple.contains("windows")
}

/// Daemon archive name: `kas-<version>-<triple>.tar.gz` (`.zip` on Windows).
pub(crate) fn daemon_archive_name(version: &str, triple: &str) -> String {
    let ext = if is_windows(triple) { "zip" } else { "tar.gz" };
    format!("kas-{version}-{triple}.{ext}")
}

/// App package name: `kas-app-<version>-<os>-<arch>.<ext>`, the shape `nsh update-manifest` reads
/// (`macos`/`linux`/`windows`, `aarch64`/`x86_64`).
pub(super) fn app_archive_name(version: &str, triple: &str) -> String {
    let arch = triple.split('-').next().unwrap_or(triple);
    let (os, ext) = if is_windows(triple) {
        ("windows", "zip")
    } else if triple.contains("apple") {
        ("macos", "tar.gz")
    } else {
        ("linux", "tar.gz")
    };
    format!("kas-app-{version}-{os}-{arch}.{ext}")
}

/// Packs `entries` of `stage` into `archive` (an absolute path): zip for `.zip`, else gzip tar.
pub(super) fn pack(stage: &Path, entries: &[&str], archive: &Path) -> Result<(), Error> {
    let zip = archive.extension().is_some_and(|ext| ext == "zip");
    let mut command = if zip && cfg!(windows) {
        // Bash on Windows puts GNU tar first; only the system bsdtar writes zip files.
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned());
        Command::new(Path::new(&root).join("System32").join("tar.exe"))
    } else {
        Command::new("tar")
    };
    // macOS tar adds `._name` entries for files with extended attributes; the daemon refuses them.
    command.env("COPYFILE_DISABLE", "1");
    command.arg(if zip { "-acf" } else { "-czf" });
    command.arg(archive).arg("-C").arg(stage).args(entries);
    run_command(STEP, command)?;
    Ok(())
}

/// SHA-256 of `file` as lowercase hex, from `sha256sum` or `shasum`.
pub(super) fn sha256_hex(file: &Path) -> Result<String, Error> {
    for (program, args) in [("sha256sum", &[][..]), ("shasum", &["-a", "256"][..])] {
        let output = Command::new(program).args(args).arg(file).output();
        let Ok(output) = output else { continue };
        if !output.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        if let Some(hash) = text
            .split_whitespace()
            .next()
            .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Ok(hash.to_ascii_lowercase());
        }
    }
    Err(fail("sha256sum or shasum is required to write SHA256SUMS"))
}

/// Replaces `dir` with an empty folder.
pub(super) fn fresh_dir(dir: &Path) -> Result<(), Error> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(io_error)?;
    }
    fs::create_dir_all(dir).map_err(io_error)
}

#[cfg(test)]
mod tests {
    use super::{app_archive_name, daemon_archive_name};

    #[test]
    fn daemon_archive_name_per_triple() {
        let cases = [
            (
                "x86_64-unknown-linux-gnu",
                "kas-1.2.3-x86_64-unknown-linux-gnu.tar.gz",
            ),
            (
                "aarch64-unknown-linux-gnu",
                "kas-1.2.3-aarch64-unknown-linux-gnu.tar.gz",
            ),
            (
                "aarch64-apple-darwin",
                "kas-1.2.3-aarch64-apple-darwin.tar.gz",
            ),
            (
                "x86_64-apple-darwin",
                "kas-1.2.3-x86_64-apple-darwin.tar.gz",
            ),
            (
                "x86_64-pc-windows-msvc",
                "kas-1.2.3-x86_64-pc-windows-msvc.zip",
            ),
        ];
        for (triple, expected) in cases {
            assert_eq!(daemon_archive_name("1.2.3", triple), expected);
        }
    }

    #[test]
    fn app_archive_name_per_triple() {
        assert_eq!(
            app_archive_name("1.2.3", "aarch64-apple-darwin"),
            "kas-app-1.2.3-macos-aarch64.tar.gz"
        );
        assert_eq!(
            app_archive_name("1.2.3", "x86_64-apple-darwin"),
            "kas-app-1.2.3-macos-x86_64.tar.gz"
        );
        assert_eq!(
            app_archive_name("1.2.3", "x86_64-unknown-linux-gnu"),
            "kas-app-1.2.3-linux-x86_64.tar.gz"
        );
        assert_eq!(
            app_archive_name("1.2.3", "x86_64-pc-windows-msvc"),
            "kas-app-1.2.3-windows-x86_64.zip"
        );
    }
}
