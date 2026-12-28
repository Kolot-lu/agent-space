//! `cargo xtask dist`: release archives of the daemon and, with `--app`, the desktop app package.

mod bundle;
mod pack;
mod stamp;
mod sums;

use crate::args::default_jobs;
use crate::run::{Error, cargo_with_jobs, run_command, tool_is_available};
pub(crate) use pack::daemon_archive_name;
use pack::{app_archive_name, fail, fresh_dir, io_error, pack, sha256_hex};
use stamp::Stamped;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Options of `cargo xtask dist`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct DistOptions {
    /// Rust target triple; the host triple when absent.
    pub(crate) target: Option<String>,
    /// Output folder; `<workspace>/dist` when absent.
    pub(crate) out: Option<PathBuf>,
    /// Release version; the workspace package version when absent.
    pub(crate) version: Option<String>,
    /// Package the desktop app instead of the daemon.
    pub(crate) app: bool,
    /// Allow a build that trusts the throwaway key named by `KAS_UPDATE_TEST_KEY`.
    pub(crate) test_key: bool,
}

/// The build-time variable that adds a throwaway update key to the daemon.
pub(crate) const TEST_KEY_ENV: &str = "KAS_UPDATE_TEST_KEY";

/// A release build must never carry the test key: refuse unless the caller asked for it.
fn check_test_key(variable_set: bool, allowed: bool) -> Result<(), Error> {
    if variable_set && !allowed {
        return Err(fail(format!(
            "{TEST_KEY_ENV} is set; a release build must not trust a test key \
             (unset it, or pass --test-key for an update test build)"
        )));
    }
    Ok(())
}

/// Builds the requested release file and records its checksum in `<out>/SHA256SUMS`.
pub(crate) fn run_dist(options: &DistOptions) -> Result<(), Error> {
    let key_set = env::var_os(TEST_KEY_ENV).is_some_and(|value| !value.is_empty());
    check_test_key(key_set, options.test_key)?;
    let triple = match &options.target {
        Some(triple) => triple.clone(),
        None => host_triple()?,
    };
    let version = options
        .version
        .as_deref()
        .map_or(env!("CARGO_PKG_VERSION"), |v| {
            v.strip_prefix('v').unwrap_or(v)
        });
    if version.is_empty()
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
    {
        return Err(fail(format!("invalid version `{version}`")));
    }
    let workspace = workspace_dir();
    let out = options
        .out
        .clone()
        .unwrap_or_else(|| workspace.join("dist"));
    fs::create_dir_all(&out).map_err(io_error)?;
    let out = out.canonicalize().map_err(io_error)?;
    let archive = if options.app {
        package_app(&workspace, &out, version, &triple)?
    } else {
        package_daemon(&workspace, &out, version, &triple)?
    };
    record_checksum(&out, &archive)?;
    println!("wrote {}", out.join(&archive).display());
    Ok(())
}

/// Builds the release `kas` for `triple`, stamped with `version`; returns the built file.
fn build_daemon(workspace: &Path, version: &str, triple: &str) -> Result<PathBuf, Error> {
    // The binary reports the version its manifests carry; keep them stamped until it is built.
    let stamped = Stamped::apply(workspace, version)?;
    let mut build = cargo_with_jobs(
        [
            "build",
            "--release",
            "-p",
            "kas-daemon",
            "--bin",
            "kas",
            "--target",
            triple,
        ],
        default_jobs(),
    );
    build.current_dir(workspace);
    run_command("build", build)?;
    drop(stamped);
    Ok(target_dir(workspace)
        .join(triple)
        .join("release")
        .join(bundle::program_name(triple)))
}

fn package_daemon(
    workspace: &Path,
    out: &Path,
    version: &str,
    triple: &str,
) -> Result<String, Error> {
    let binary = build_daemon(workspace, version, triple)?;
    let file = bundle::program_name(triple);
    let stage = out.join(format!(".stage-{triple}"));
    fresh_dir(&stage)?;
    fs::copy(&binary, stage.join(file)).map_err(io_error)?;
    let name = daemon_archive_name(version, triple);
    pack(&stage, &[file], &out.join(&name))?;
    fs::remove_dir_all(&stage).map_err(io_error)?;
    Ok(name)
}

fn package_app(workspace: &Path, out: &Path, version: &str, triple: &str) -> Result<String, Error> {
    if triple != host_triple()? {
        return Err(fail(
            "the app can only be packaged for the host target (nsh packages on its own OS)",
        ));
    }
    if !tool_is_available("nsh") {
        return Err(Error::MissingTool {
            tool: "nsh".to_owned(),
            install: crate::run::install_hint("nsh"),
        });
    }
    let os = env::consts::OS;
    if !matches!(os, "macos" | "linux" | "windows") {
        return Err(Error::UnsupportedOs { os: os.to_owned() });
    }
    // The app ships the daemon it was built with: same version, same target.
    let daemon = build_daemon(workspace, version, triple)?;
    let app_dir = workspace.join("app");
    let stage = out.join(format!(".app-{triple}"));
    fresh_dir(&stage)?;
    bundle::with_staged(&app_dir, &daemon, triple, || {
        run_nsh_package(&app_dir, &stage, os, version)
    })?;
    finish_app(&stage, out, version, triple, os)
}

fn run_nsh_package(app_dir: &Path, stage: &Path, os: &str, version: &str) -> Result<(), Error> {
    let mut package = Command::new("nsh");
    package.args(["package", "--target", os, "--app-version", version, "-o"]);
    package.arg(stage).current_dir(app_dir);
    // macOS signing: nsh signs only when asked, so without `KAS_SIGN_IDENTITY` pass `-` (ad hoc).
    if os == "macos" {
        package.args(["--sign", &sign_identity(env::var("KAS_SIGN_IDENTITY").ok())]);
    }
    run_command("nsh package", package).map(drop)
}

fn finish_app(
    stage: &Path,
    out: &Path,
    version: &str,
    triple: &str,
    os: &str,
) -> Result<String, Error> {
    let name = app_archive_name(version, triple);
    let target = out.join(&name);
    if os == "macos" {
        let bundle = find_with_suffix(stage, ".app")?;
        pack(stage, &[&bundle], &target)?;
    } else {
        let produced = find_with_suffix(stage, update_archive_suffix(&name))?;
        fs::copy(stage.join(produced), &target).map_err(io_error)?;
    }
    fs::remove_dir_all(stage).map_err(io_error)?;
    Ok(name)
}

/// nsh writes `<App name>.tar.gz` and, for the updater, `<App-name>-<version>-<os>-<arch>.tar.gz`
/// (`.zip` on Windows). The release carries the second one, whose name ends like ours.
fn update_archive_suffix(app_archive: &str) -> &str {
    app_archive.strip_prefix("kas-app").unwrap_or(app_archive)
}

/// The single entry of `dir` whose name ends in `suffix`.
fn find_with_suffix(dir: &Path, suffix: &str) -> Result<String, Error> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).map_err(io_error)? {
        let name = entry
            .map_err(io_error)?
            .file_name()
            .to_string_lossy()
            .into_owned();
        if name.ends_with(suffix) {
            found.push(name);
        }
    }
    match <[String; 1]>::try_from(found) {
        Ok([name]) => Ok(name),
        Err(other) => Err(fail(format!(
            "expected one *{suffix} in {}, found {}",
            dir.display(),
            other.len()
        ))),
    }
}

fn record_checksum(out: &Path, archive: &str) -> Result<(), Error> {
    let hash = sha256_hex(&out.join(archive))?;
    let path = out.join("SHA256SUMS");
    let existing = fs::read_to_string(&path).unwrap_or_default();
    fs::write(&path, sums::upsert(&existing, &hash, archive)).map_err(io_error)
}

pub(crate) fn host_triple() -> Result<String, Error> {
    let output = Command::new("rustc")
        .arg("-vV")
        .output()
        .map_err(io_error)?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .map(str::to_owned)
        .ok_or_else(|| fail("could not read the host triple from `rustc -vV`"))
}

pub(crate) fn workspace_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The `nsh package --sign` value: the configured identity, or `-` (ad hoc) when none is set.
fn sign_identity(configured: Option<String>) -> String {
    configured
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "-".to_owned())
}

fn target_dir(workspace: &Path) -> PathBuf {
    env::var_os("CARGO_TARGET_DIR").map_or_else(|| workspace.join("target"), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::{
        app_archive_name, check_test_key, find_with_suffix, sign_identity, update_archive_suffix,
    };

    #[test]
    fn signing_falls_back_to_ad_hoc() {
        assert_eq!(sign_identity(None), "-");
        assert_eq!(sign_identity(Some(String::new())), "-");
        assert_eq!(sign_identity(Some("Developer ID".into())), "Developer ID");
    }

    #[test]
    fn a_test_key_needs_the_explicit_flag() {
        assert!(check_test_key(false, false).is_ok());
        assert!(check_test_key(false, true).is_ok());
        assert!(check_test_key(true, true).is_ok());
        assert!(check_test_key(true, false).is_err());
    }

    #[test]
    fn the_update_archive_is_picked_next_to_the_plain_one() {
        let dir = std::env::temp_dir().join(format!("kas-dist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        for (triple, plain, update) in [
            (
                "x86_64-unknown-linux-gnu",
                "Kolot Agent Space.tar.gz",
                "Kolot-Agent-Space-1.2.3-linux-x86_64.tar.gz",
            ),
            (
                "x86_64-pc-windows-msvc",
                "Kolot Agent Space.zip",
                "Kolot-Agent-Space-1.2.3-windows-x86_64.zip",
            ),
        ] {
            for file in [plain, update] {
                std::fs::write(dir.join(file), "").expect("file");
            }
            let name = app_archive_name("1.2.3", triple);
            let found = find_with_suffix(&dir, update_archive_suffix(&name)).expect("one match");
            assert_eq!(found, update);
        }
        std::fs::remove_dir_all(&dir).expect("clean up");
    }
}
