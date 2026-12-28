//! Ports for downloading and placing an app-managed provider binary.

use crate::ports::InstallProgress;
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Maximum length of an install version directory segment (including the first character).
const MAX_VERSION_LEN: usize = 64;

/// Rejects version strings that are unsafe as a single filesystem path segment.
///
/// Allowed: `^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$` (rejects `.`, `..`, slashes and empty).
///
/// # Errors
/// Returns [`AppError::Validation`] when the version is empty, too long, or contains
/// characters outside the allow-list.
pub fn validate_version(version: &str) -> AppResult<()> {
    if version.is_empty() {
        return Err(AppError::Validation(
            "install version must not be empty".into(),
        ));
    }
    if version == "." || version == ".." {
        return Err(AppError::Validation(format!(
            "install version `{version}` is not allowed"
        )));
    }
    if version.len() > MAX_VERSION_LEN {
        return Err(AppError::Validation(format!(
            "install version is longer than {MAX_VERSION_LEN} characters"
        )));
    }
    let mut chars = version.chars();
    let Some(first) = chars.next() else {
        return Err(AppError::Validation(
            "install version must not be empty".into(),
        ));
    };
    if !first.is_ascii_alphanumeric() {
        return Err(AppError::Validation(format!(
            "install version `{version}` must start with an ASCII letter or digit"
        )));
    }
    if chars.any(|ch| !(ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '+' | '-'))) {
        return Err(AppError::Validation(format!(
            "install version `{version}` contains disallowed characters"
        )));
    }
    Ok(())
}

/// How an artifact's integrity is checked after download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verify {
    /// Lowercase hex SHA-256 digest of the downloaded bytes.
    Sha256(String),
    /// HTTPS URL only; Cursor publishes no checksum.
    HttpsOnly,
}

/// How a downloaded blob becomes files under the version directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unpack {
    /// Single executable written to [`Artifact::dest`].
    Executable,
    /// Gzip-compressed tar archive extracted into the version directory.
    TarGz,
    /// Zip archive extracted into the version directory.
    Zip,
    /// Gzip-compressed tar archive of which only the file named by [`Artifact::dest`] is kept.
    TarGzFile,
    /// Zip archive of which only the file named by [`Artifact::dest`] is kept.
    ZipFile,
}

/// One downloadable piece of an install plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    /// HTTPS URL of the blob.
    pub url: String,
    /// Expected size in bytes, when known (sanity check).
    pub size: Option<u64>,
    /// Integrity check after download.
    pub verify: Verify,
    /// How to place the blob into the version directory.
    pub unpack: Unpack,
    /// Relative path under the version directory for an [`Unpack::Executable`], or ignored for archives.
    pub dest: PathBuf,
}

/// Resolved download plan for one provider version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    /// Provider being installed.
    pub provider: ProviderId,
    /// Version id used as the directory name under `<data>/providers/<id>/`.
    pub version: String,
    /// Artifacts to fetch in order.
    pub artifacts: Vec<Artifact>,
    /// Relative path of the binary that will be launched, under the version directory.
    pub entry: PathBuf,
}

impl InstallPlan {
    /// Checks that [`Self::version`] is a safe single path segment before any directory join.
    ///
    /// # Errors
    /// Returns the same errors as [`validate_version`].
    pub fn validate(&self) -> AppResult<()> {
        validate_version(&self.version)
    }
}

/// Shared cancel signal for an in-flight install.
#[derive(Debug, Clone)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    /// Creates a flag that is not cancelled.
    #[must_use]
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    /// Marks the install as cancelled.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Returns whether [`Self::cancel`] was called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

impl Default for CancelFlag {
    fn default() -> Self {
        Self::new()
    }
}

/// Builds an [`InstallPlan`] for the latest release of a provider.
#[async_trait::async_trait]
pub trait InstallPlanner: Send + Sync {
    /// Resolves the latest installable artifacts for `provider`.
    ///
    /// # Errors
    /// Returns validation or fetch failures from the planner.
    async fn latest(&self, provider: &ProviderId) -> AppResult<InstallPlan>;

    /// Resolves the latest adapter of `provider` alone, for a CLI the user installed.
    /// The plan's version is the adapter's own.
    ///
    /// # Errors
    /// Returns validation when the provider has no adapter, or fetch failures.
    async fn adapter(&self, provider: &ProviderId) -> AppResult<InstallPlan> {
        Err(crate::AppError::Validation(format!(
            "no adapter to download for `{provider}`"
        )))
    }
}

/// Downloads and unpacks install artifacts.
#[async_trait::async_trait]
pub trait ArtifactFetcher: Send + Sync {
    /// Fetches a small text document (manifest, release JSON, install script).
    ///
    /// # Errors
    /// Returns network or HTTP failures.
    async fn get_text(&self, url: &str) -> AppResult<String>;

    /// Downloads `artifact` into `version_dir`, reporting progress and honouring `cancel`.
    ///
    /// # Errors
    /// Returns network, verification, unpack or cancel failures.
    async fn fetch(
        &self,
        artifact: &Artifact,
        version_dir: &Path,
        progress: &(dyn Fn(InstallProgress) + Send + Sync),
        cancel: &CancelFlag,
    ) -> AppResult<()>;
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::validate_version;

    #[test]
    fn accepts_typical_versions() {
        validate_version("1.0.0").expect("semver");
        validate_version("2026.12.10-bbb5732").expect("cursor lab id");
        validate_version("a").expect("single char");
    }

    #[test]
    fn rejects_traversal_and_empty() {
        assert!(validate_version("").is_err());
        assert!(validate_version(".").is_err());
        assert!(validate_version("..").is_err());
        assert!(validate_version("a/b").is_err());
        assert!(validate_version("a\\b").is_err());
        assert!(validate_version("../x").is_err());
    }

    #[test]
    fn rejects_over_long() {
        let long = "a".repeat(65);
        assert!(validate_version(&long).is_err());
        let ok = "a".repeat(64);
        validate_version(&ok).expect("64 chars ok");
    }
}
