//! Ports and value types for importing a project archive.

use crate::AppResult;
use crate::ports::{ArchiveOptions, ManifestProject};
use kas_domain::{ProjectId, RepoId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// How the store writes one archived project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteMode {
    /// Keep rows whose id exists, add the others; existing rows are never edited.
    Merge,
    /// New ids for the project and every entity, one id map for all references.
    Copy,
    /// Delete the local project's data, then import with the original ids.
    Replace,
}

/// Where a repo of the archived project lives on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoPlacement {
    /// Repo name as archived.
    pub name: String,
    /// Working copy on this device; `None` keeps the repo marked missing.
    pub path: Option<PathBuf>,
}

/// Everything the store needs to write one project.
#[derive(Debug, Clone)]
pub struct ProjectImportPlan {
    /// Write mode.
    pub mode: WriteMode,
    /// Where each archived repo lives here.
    pub repos: Vec<RepoPlacement>,
    /// Sections the archive carries.
    pub options: ArchiveOptions,
}

/// A repo of the project after the import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedRepo {
    /// Repo id in the target project.
    pub id: RepoId,
    /// Repo name.
    pub name: String,
    /// Folder recorded for the repo.
    pub path: PathBuf,
    /// False when the repo stayed missing.
    pub placed: bool,
}

/// What the store wrote for one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectImported {
    /// Target project id (new in Copy mode).
    pub project: ProjectId,
    /// Entity file → rows inserted.
    pub inserted: BTreeMap<String, u64>,
    /// Entity file → rows kept as they were (Merge only).
    pub kept: BTreeMap<String, u64>,
    /// Repos of the target project.
    pub repos: Vec<ImportedRepo>,
    /// Placeholder names no target secret matched.
    pub secrets_missing: BTreeSet<String>,
    /// Non-fatal notes.
    pub warnings: Vec<String>,
}

/// Writes one archived project into the database in a single transaction.
#[async_trait::async_trait]
pub trait ArchiveImport: Send + Sync {
    /// Reads the project's entity files from the unpacked `dir`, applies the upgrader chain
    /// per row and writes everything or nothing.
    ///
    /// # Errors
    /// Validation for malformed rows; storage and I/O failures. A failure leaves the
    /// project as it was.
    async fn import_project(
        &self,
        dir: &Path,
        project: &ManifestProject,
        plan: &ProjectImportPlan,
    ) -> AppResult<ProjectImported>;
}

/// Git operations the import needs on this device.
#[async_trait::async_trait]
pub trait RepoCloner: Send + Sync {
    /// `git clone <url> <into>`; no credentials are passed and prompts are off.
    ///
    /// # Errors
    /// Validation when `into` exists and is not empty; runtime failures from git.
    async fn clone_repo(&self, url: &str, into: &Path) -> AppResult<()>;
}
