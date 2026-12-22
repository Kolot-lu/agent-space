//! Request, report and preview types of the project archive.

use crate::events::EventBus;
use crate::ports::SecretRepo;
use crate::ports::{
    ArchiveImport, ArchiveOptions, ArchiveOrigin, ArchiveSink, ArchiveSource, ArchiveUnpacker,
    FolderScanner, RepoCloner,
};
use crate::services::SecretRedaction;
use kas_domain::ProjectId;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Which projects an export covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportSelection {
    /// Exactly these projects, in this order.
    Projects(Vec<ProjectId>),
    /// Every project on this device.
    All,
}

/// Input of [`super::DataService::export`].
#[derive(Debug, Clone)]
pub struct ExportRequest {
    /// Projects to write.
    pub projects: ExportSelection,
    /// Optional sections.
    pub options: ArchiveOptions,
    /// Output file; must not exist yet.
    pub path: PathBuf,
}

/// Rows written for one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectExport {
    /// Project id.
    pub id: ProjectId,
    /// Project name.
    pub name: String,
    /// Entity file → rows.
    pub rows: BTreeMap<String, u64>,
}

/// Result of an export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
    /// Written file.
    pub path: PathBuf,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Per-project counts.
    pub projects: Vec<ProjectExport>,
}

/// A repo of an archived project and whether this device has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoPreview {
    /// Repo name.
    pub name: String,
    /// Remote URL, when the repo had one.
    pub remote: Option<String>,
    /// Folder on the source machine (informative only).
    pub original_path: String,
    /// True when neither the folder nor a repo with this remote exists here.
    pub missing: bool,
}

/// One entity file written by an older schema than this build writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatUpgrade {
    /// Entity file, relative to the project directory.
    pub file: String,
    /// Version found in the file.
    pub from: u32,
    /// Version this build reads natively.
    pub to: u32,
}

/// Dry-run plan for one archived project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPreview {
    /// Archived project id.
    pub id: String,
    /// Archived project name.
    pub name: String,
    /// Entity file → rows.
    pub counts: BTreeMap<String, u64>,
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

/// Result of [`super::DataService::inspect_archive`]; nothing was written.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// One entry per archived project.
    pub projects: Vec<ProjectPreview>,
}

/// Adapters the archive operations need.
pub struct ArchiveDeps {
    /// Writes archives from the database.
    pub sink: Arc<dyn ArchiveSink>,
    /// Reads unpacked archives.
    pub source: Arc<dyn ArchiveSource>,
    /// Safe unpack into a private temp dir.
    pub unpacker: Arc<dyn ArchiveUnpacker>,
    /// Secret metadata (missing-secret check).
    pub secrets: Arc<dyn SecretRepo>,
    /// Per-project secret redaction, when the daemon installed one.
    pub redaction: Option<Arc<SecretRedaction>>,
    /// This machine, written into manifests.
    pub origin: ArchiveOrigin,
    /// Writes archived projects into the database.
    pub importer: Arc<dyn ArchiveImport>,
    /// Clones repos that are missing here.
    pub cloner: Arc<dyn RepoCloner>,
    /// Checks folders chosen for archived repos.
    pub scanner: Arc<dyn FolderScanner>,
    /// Announces imported projects (code index rebuild), when a daemon is running.
    pub bus: Option<Arc<dyn EventBus>>,
}
