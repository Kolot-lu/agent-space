//! Builds the daemon three times with the real release path (`xtask dist`): the installed
//! version, the version it updates to, and a development build.

use super::proc::exe_name;
use super::{Result, fail, io_error};
use crate::dist::{TEST_KEY_ENV, daemon_archive_name};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The version that is installed and the one it updates to.
pub(super) const INSTALLED: &str = "1.1.0";
pub(super) const NEXT: &str = "1.2.0";
/// What a plain workspace build reports; such a build never updates itself.
pub(super) const DEV: &str = "0.0.0";

/// One built version: the executable and its release archive.
pub(super) struct Built {
    pub(super) binary: PathBuf,
    pub(super) archive: Vec<u8>,
    pub(super) archive_name: String,
}

/// The three builds.
pub(super) struct Builds {
    pub(super) installed: Built,
    pub(super) next: Built,
    pub(super) dev: Built,
}

/// Builds all versions under `root`, trusting `test_key_hex`. Cargo keeps the outputs in
/// `<root>/cargo`, so a second run only relinks what changed.
pub(super) fn build_all(root: &Path, triple: &str, test_key_hex: &str) -> Result<Builds> {
    let build = |version: &str| build_one(root, triple, test_key_hex, version);
    Ok(Builds {
        installed: build(INSTALLED)?,
        next: build(NEXT)?,
        dev: build(DEV)?,
    })
}

fn build_one(root: &Path, triple: &str, test_key_hex: &str, version: &str) -> Result<Built> {
    let out = root.join(format!("dist-{version}"));
    let target = root.join("cargo");
    println!("==> building kas {version}");
    let mut dist = Command::new(std::env::current_exe().map_err(io_error)?);
    dist.args([
        "dist",
        "--test-key",
        "--version",
        version,
        "--target",
        triple,
        "--out",
    ])
    .arg(&out)
    .env("CARGO_TARGET_DIR", &target)
    .env(TEST_KEY_ENV, test_key_hex)
    // Speed over size: the update path does not care how fast the daemon runs.
    .env("CARGO_PROFILE_RELEASE_LTO", "off")
    .env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "16")
    .env("CARGO_PROFILE_RELEASE_OPT_LEVEL", "0");
    let status = dist.status().map_err(io_error)?;
    if !status.success() {
        return Err(fail(format!("building kas {version} failed with {status}")));
    }
    let built = target.join(triple).join("release").join(exe_name());
    let binary = root.join(format!(
        "kas-{version}{}",
        if cfg!(windows) { ".exe" } else { "" }
    ));
    fs::copy(&built, &binary).map_err(io_error)?;
    let archive_name = daemon_archive_name(version, triple);
    let archive = fs::read(out.join(&archive_name)).map_err(io_error)?;
    // The archive is read once; the folder only held it.
    fs::remove_dir_all(&out).map_err(io_error)?;
    Ok(Built {
        binary,
        archive,
        archive_name,
    })
}
