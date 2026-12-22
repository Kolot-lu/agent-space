//! Project archive (export / import) payloads on the wire.

use crate::ids::ProjectId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Optional sections of an archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArchiveOptions {
    /// Write agent history (chats, events, usage).
    pub include_history: bool,
    /// Write the code index and search vectors.
    pub include_index: bool,
    /// Write attachment blobs.
    pub include_attachments: bool,
}

/// Machine that wrote an archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArchiveOrigin {
    /// Device name as the source machine reported it.
    pub device_name: String,
    /// `macos`, `linux` or `windows`.
    pub os: String,
}

/// Rows of one entity file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EntityCount {
    /// Entity file, relative to the project directory.
    pub file: String,
    /// Rows in the file.
    pub rows: u64,
}

/// One project written by an export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExportedProject {
    /// Project id.
    pub id: ProjectId,
    /// Project name.
    pub name: String,
    /// Rows per entity file.
    pub rows: Vec<EntityCount>,
}

/// Result of [`Command::ExportProjects`](crate::Command::ExportProjects).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExportReport {
    /// Written file (absolute, on the daemon machine).
    pub path: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Per-project counts.
    pub projects: Vec<ExportedProject>,
}

/// A repo of an archived project and whether this device has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoPreview {
    /// Repo name.
    pub name: String,
    /// Remote URL, when the repo had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remote: Option<String>,
    /// Folder on the source machine (informative only).
    pub original_path: String,
    /// True when neither the folder nor a repo with this remote exists here.
    pub missing: bool,
}

/// One entity file written by an older schema than this build writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FormatUpgrade {
    /// Entity file, relative to the project directory.
    pub file: String,
    /// Version found in the file.
    pub from: u32,
    /// Version this build reads natively.
    pub to: u32,
}

/// Dry-run plan for one archived project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectPreview {
    /// Archived project id.
    pub id: String,
    /// Archived project name.
    pub name: String,
    /// Rows per entity file.
    pub counts: Vec<EntityCount>,
    /// A local project already has this id.
    pub id_conflict: bool,
    /// A local project with another id has this name.
    pub name_conflict: bool,
    /// Repos and whether they exist here.
    pub repos: Vec<RepoPreview>,
    /// Secret names used by placeholders.
    pub secrets_referenced: Vec<String>,
    /// Referenced names the same-named local project does not have.
    pub secrets_missing: Vec<String>,
    /// Files that need the upgrader chain.
    pub upgrades: Vec<FormatUpgrade>,
}

/// Result of [`Command::InspectArchive`](crate::Command::InspectArchive); nothing was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ArchivePreview {
    /// Archive format version.
    pub format_version: u32,
    /// App version that wrote it.
    pub app_version: String,
    /// RFC 3339 export time.
    pub exported_at: String,
    /// Writing machine.
    pub source: ArchiveOrigin,
    /// Options the export ran with.
    pub options: ArchiveOptions,
    /// Size of the archive file in bytes.
    pub size_bytes: u64,
    /// One entry per archived project.
    pub projects: Vec<ProjectPreview>,
}

/// How one archived project is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RepoChoice {
    /// An existing working copy; it must be a git repo.
    UseFolder {
        /// Absolute folder on the daemon machine.
        path: String,
    },
    /// Clone `url` into `into`.
    Clone {
        /// Remote to clone.
        url: String,
        /// Target folder; must not exist or be empty.
        into: String,
    },
    /// Leave the repo missing; its tasks stay.
    Skip,
}

/// A [`RepoChoice`] for the archived repo called `repo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoSelection {
    /// Repo name as archived.
    pub repo: String,
    /// What to do with it.
    pub choice: RepoChoice,
    /// Accept a folder whose remote differs from the archived one.
    #[serde(default)]
    pub confirm_mismatch: bool,
}

/// The decision for one archived project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ImportChoice {
    /// Archived project id.
    pub project: ProjectId,
    /// Write mode.
    pub mode: ImportMode,
    /// Repo decisions.
    #[serde(default)]
    pub repos: Vec<RepoSelection>,
}

/// What happened to one repo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RepoOutcome {
    /// An existing folder was linked.
    Linked {
        /// Folder.
        path: String,
    },
    /// The repo was cloned into the folder.
    Cloned {
        /// Folder.
        path: String,
    },
    /// The repo stayed missing.
    Missing,
}

/// A repo and what happened to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoReport {
    /// Repo name.
    pub name: String,
    /// Result.
    pub outcome: RepoOutcome,
}

/// Result of one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProjectOutcome {
    /// Written; the target project id is new in Copy mode.
    Imported {
        /// Target project.
        project: ProjectId,
        /// Rows inserted per entity file.
        inserted: Vec<EntityCount>,
        /// Rows kept as they were (Merge).
        kept: Vec<EntityCount>,
    },
    /// Not written, by choice.
    Skipped,
    /// Nothing was written for this project.
    Failed {
        /// Why, as the daemon reported it.
        message: String,
    },
}

/// Report of one archived project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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

/// Result of [`Command::ImportArchive`](crate::Command::ImportArchive).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ImportReport {
    /// Name of the database backup taken before the first write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub backup: Option<String>,
    /// One entry per archived project.
    pub projects: Vec<ProjectImportReport>,
    /// Projects whose code index was queued for a rebuild.
    pub index_queued: Vec<ProjectId>,
}
