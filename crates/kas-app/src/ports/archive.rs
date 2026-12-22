//! Ports and value types for the project archive (`.agentspace`, format v1).

use crate::AppResult;
use crate::ports::CancelFlag;
use kas_domain::{ProjectId, Redactor};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `format` value of every manifest.
pub const ARCHIVE_FORMAT: &str = "agentspace-archive";
/// `format_version` written by this build.
pub const ARCHIVE_FORMAT_VERSION: u32 = 1;
/// Name of the manifest entry at the archive root.
pub const MANIFEST_FILE: &str = "manifest.json";

/// Which optional sections an export carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ArchiveOptions {
    /// Agents, events, messages, feed, questions, usage and changesets.
    pub include_history: bool,
    /// Code files, symbols and search chunks.
    pub include_index: bool,
    /// Attachment blobs (rows keep metadata either way).
    pub include_attachments: bool,
}

/// Machine that wrote the archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveOrigin {
    /// Human-readable device name.
    pub device_name: String,
    /// `macos`, `linux` or `windows`.
    pub os: String,
}

/// Row count and checksum of one entity file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityEntry {
    /// Number of JSONL lines.
    pub rows: u64,
    /// Lowercase hex SHA-256 of the file bytes.
    pub sha256: String,
}

/// One project section of the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestProject {
    /// Project id as written.
    pub id: String,
    /// Project name.
    pub name: String,
    /// Directory inside the archive (`projects/<id>/`).
    pub dir: String,
    /// Entity file (relative to `dir`) → rows and checksum.
    pub entities: BTreeMap<String, EntityEntry>,
}

/// Parsed `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveManifest {
    /// Always [`ARCHIVE_FORMAT`].
    pub format: String,
    /// Archive format version.
    pub format_version: u32,
    /// App version that wrote the file.
    pub app_version: String,
    /// RFC 3339 export time.
    pub exported_at: String,
    /// Writing machine.
    pub source: ArchiveOrigin,
    /// `projects` or `template`.
    pub kind: String,
    /// Exported projects.
    pub projects: Vec<ManifestProject>,
    /// Options the export ran with.
    pub options: ArchiveOptions,
}

/// One project an export covers.
#[derive(Debug, Clone)]
pub struct ArchiveProject {
    /// Project id.
    pub id: ProjectId,
    /// Project name.
    pub name: String,
    /// Masks known secret values found in the rows, when available.
    pub redactor: Option<Arc<Redactor>>,
    /// Folder holding the project's skill files (`<name>/…`), when the project has one.
    pub skills_root: Option<PathBuf>,
}

/// Everything a sink needs to write one archive file.
#[derive(Debug, Clone)]
pub struct ArchivePlan {
    /// Output file.
    pub path: PathBuf,
    /// Projects to write, in order.
    pub projects: Vec<ArchiveProject>,
    /// Section switches.
    pub options: ArchiveOptions,
    /// App version for the manifest.
    pub app_version: String,
    /// RFC 3339 export time.
    pub exported_at: String,
    /// Writing machine.
    pub source: ArchiveOrigin,
}

/// Rows written so far for one entity file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportProgress {
    /// Project being written.
    pub project: ProjectId,
    /// Entity file name (relative to the project directory).
    pub entity: String,
    /// Rows written so far in this file.
    pub rows: u64,
}

/// Progress callback for [`ArchiveSink::write`].
pub type ProgressFn<'a> = &'a (dyn Fn(ExportProgress) + Send + Sync);

/// Writes a `.agentspace` file, reading rows from the database one by one.
#[async_trait::async_trait]
pub trait ArchiveSink: Send + Sync {
    /// Streams every selected project into `plan.path`, writes the manifest last
    /// and returns it. A partial file is removed on failure.
    ///
    /// # Errors
    /// Storage or I/O failures.
    async fn write(
        &self,
        plan: &ArchivePlan,
        progress: ProgressFn<'_>,
    ) -> AppResult<ArchiveManifest>;

    /// Like [`ArchiveSink::write`], but stops with [`crate::AppError::Cancelled`] soon
    /// after `cancel` is set. The writer has finished (and released the file) when this
    /// returns. The default ignores the flag.
    ///
    /// # Errors
    /// As [`ArchiveSink::write`], plus [`crate::AppError::Cancelled`].
    async fn write_cancellable(
        &self,
        plan: &ArchivePlan,
        progress: ProgressFn<'_>,
        _cancel: &CancelFlag,
    ) -> AppResult<ArchiveManifest> {
        self.write(plan, progress).await
    }
}

/// What a project directory of an unpacked archive holds, without importing it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProjectScan {
    /// The `data` of the single `project.json` line.
    pub project: Value,
    /// Highest `v` seen per entity file.
    pub versions: BTreeMap<String, u32>,
    /// Names used by `{"$secret": NAME}` placeholders.
    pub secret_refs: BTreeSet<String>,
}

/// Reads an already, safely unpacked archive directory.
#[async_trait::async_trait]
pub trait ArchiveSource: Send + Sync {
    /// Parses and validates `manifest.json` in `dir`.
    ///
    /// # Errors
    /// Validation when the manifest is missing, malformed or from a newer format.
    async fn read_manifest(&self, dir: &Path) -> AppResult<ArchiveManifest>;

    /// Checks every entity file against its manifest checksum.
    ///
    /// # Errors
    /// Validation naming the first file whose bytes do not match.
    async fn verify(&self, dir: &Path, manifest: &ArchiveManifest) -> AppResult<()>;

    /// Reads the project description, entity versions and secret placeholders.
    ///
    /// # Errors
    /// Validation for malformed lines; I/O failures.
    async fn scan_project(&self, dir: &Path, project: &ManifestProject) -> AppResult<ProjectScan>;
}

/// A safely unpacked archive in a private temp directory, removed on drop.
#[derive(Debug)]
pub struct UnpackedArchive {
    dir: PathBuf,
}

impl UnpackedArchive {
    /// Takes ownership of `dir`.
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Root of the unpacked tree.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for UnpackedArchive {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Safe unpack of an archive file into a private temp directory (limits on).
#[async_trait::async_trait]
pub trait ArchiveUnpacker: Send + Sync {
    /// Unpacks `archive`; links, absolute and `..` paths are refused or skipped.
    ///
    /// # Errors
    /// Validation `"Archive refused: …"` or `"Not an archive …"`; runtime failures.
    async fn unpack(&self, archive: &Path) -> AppResult<UnpackedArchive>;
}
