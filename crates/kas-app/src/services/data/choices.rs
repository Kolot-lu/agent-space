//! What the user decides per archived project, and what an import reports back.

use kas_domain::ProjectId;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How one archived project is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    /// Keep rows whose id exists, add the others.
    Merge,
    /// New ids for the project and everything in it.
    Copy,
    /// Delete the local project's data, then import with the original ids.
    Replace,
    /// Leave the project out.
    Skip,
}

/// Where a repo of an archived project comes from on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoChoice {
    /// An existing working copy; it must be a git repo.
    UseFolder(PathBuf),
    /// Clone `url` into `into`.
    Clone {
        /// Remote to clone.
        url: String,
        /// Target folder; must not exist or be empty.
        into: PathBuf,
    },
    /// Leave the repo missing; its tasks stay.
    Skip,
}

/// A [`RepoChoice`] for the archived repo called `repo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoSelection {
    /// Repo name as archived.
    pub repo: String,
    /// What to do with it.
    pub choice: RepoChoice,
    /// Accept a folder whose remote differs from the archived one.
    pub confirm_mismatch: bool,
}

/// The decision for one archived project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportChoice {
    /// Archived project id.
    pub project: ProjectId,
    /// Write mode.
    pub mode: ImportMode,
    /// Repo decisions; repos without one are found by their archived path or left missing.
    pub repos: Vec<RepoSelection>,
}

/// Input of [`super::DataService::import`].
#[derive(Debug, Clone)]
pub struct ImportRequest {
    /// Archive file.
    pub path: PathBuf,
    /// One decision per archived project; projects without one are skipped.
    pub per_project: Vec<ImportChoice>,
}

/// What happened to one repo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoOutcome {
    /// An existing folder was linked.
    Linked(PathBuf),
    /// The repo was cloned into the folder.
    Cloned(PathBuf),
    /// The repo stayed missing.
    Missing,
}

/// A repo and what happened to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoReport {
    /// Repo name.
    pub name: String,
    /// Result.
    pub outcome: RepoOutcome,
}

/// Projects written so far by an import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportProgress {
    /// Projects finished (imported or failed).
    pub done: u32,
    /// Projects the import will write.
    pub total: u32,
}

/// Progress callback for [`super::DataService::import_with_progress`].
pub type ImportProgressFn<'a> = &'a (dyn Fn(ImportProgress) + Send + Sync);

/// Result of one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectOutcome {
    /// Written; the target project id is new in Copy mode.
    Imported {
        /// Target project.
        project: ProjectId,
        /// Entity file → rows inserted.
        inserted: BTreeMap<String, u64>,
        /// Entity file → rows kept as they were (Merge).
        kept: BTreeMap<String, u64>,
    },
    /// Not written, by choice.
    Skipped,
    /// Nothing was written for this project.
    Failed(String),
}

/// Report of one archived project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectImportReport {
    /// Archived project id.
    pub source: String,
    /// Archived project name.
    pub name: String,
    /// Chosen mode.
    pub mode: ImportMode,
    /// What happened.
    pub outcome: ProjectOutcome,
    /// Repos, in archive order.
    pub repos: Vec<RepoReport>,
    /// Secret names the target project does not have.
    pub secrets_missing: Vec<String>,
    /// Non-fatal notes.
    pub warnings: Vec<String>,
}

/// Result of [`super::DataService::import`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// Name of the database backup taken before the first write.
    pub backup: Option<String>,
    /// One entry per archived project.
    pub projects: Vec<ProjectImportReport>,
    /// Projects whose code index was queued for a rebuild.
    pub index_queued: Vec<ProjectId>,
}

impl ImportReport {
    /// True when any project failed.
    #[must_use]
    pub fn has_failures(&self) -> bool {
        self.projects
            .iter()
            .any(|project| matches!(project.outcome, ProjectOutcome::Failed(_)))
    }
}
