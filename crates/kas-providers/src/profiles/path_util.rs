//! Shared PATH / version helpers for provider profiles.

use crate::cli::{Caller, log_start};
use crate::process::VERSION_PROBE_TIMEOUT;
use kas_app::{ProcessSpawner, ProcessSpec};
use kas_domain::ProviderId;
use std::env;
use std::path::{Path, PathBuf};

/// Locates `name` on `PATH`.
#[must_use]
pub(crate) fn find_on_path(name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Returns `Some(path)` when `override_env` names an existing file.
#[must_use]
pub(crate) fn resolve_env_override(override_env: &str) -> Option<PathBuf> {
    let override_path = env::var(override_env).ok()?;
    let path = PathBuf::from(override_path);
    path.is_file().then_some(path)
}

/// Env override when it points at a file, otherwise `binary_name` on `PATH`.
#[must_use]
pub(crate) fn resolve_override_or_path(override_env: &str, binary_name: &str) -> Option<PathBuf> {
    resolve_env_override(override_env).or_else(|| find_on_path(binary_name))
}

/// Runs `binary --version` (stdout only, bounded) and returns the first line when successful.
pub(crate) async fn probe_version(
    spawner: &dyn ProcessSpawner,
    binary: &Path,
    provider: &ProviderId,
    caller: Caller,
) -> Option<String> {
    log_start(provider, caller, binary, &["--version"]);
    let spec = ProcessSpec::new(binary, env::temp_dir()).args(["--version"]);
    let output = spawner.output(spec, VERSION_PROBE_TIMEOUT).await.ok()?;
    if !output.success() {
        return None;
    }
    let line = output.text.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_owned())
    }
}

/// Resolves a profile binary path: absolute file, bare name on PATH, or existing path.
#[must_use]
pub(crate) fn resolve_binary(binary: &Path, bare_name: &str) -> Option<PathBuf> {
    if binary.is_file() {
        return Some(binary.to_path_buf());
    }
    if binary.as_os_str() == bare_name {
        return find_on_path(bare_name);
    }
    find_on_path(&binary.display().to_string()).or_else(|| {
        if binary.exists() {
            Some(binary.to_path_buf())
        } else {
            None
        }
    })
}
