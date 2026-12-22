//! One scripted double behind every archive port, for `/ui` export and import tests.

use kas_app::AppResult;
use kas_app::ports::{
    ArchiveImport, ArchiveManifest, ArchiveOptions, ArchiveOrigin, ArchivePlan, ArchiveSink,
    ArchiveSource, ArchiveUnpacker, CancelFlag, ExportProgress, ManifestProject, ProgressFn,
    ProjectImportPlan, ProjectImported, ProjectScan, RepoCloner, UnpackedArchive, WriteMode,
};
use kas_app::{AppError, ArchiveDeps};
use kas_domain::ProjectId;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::Notify;

/// Archive ports that write a stub file and read back a scripted manifest.
#[derive(Default)]
pub struct FakeArchive {
    /// Projects the archive "contains": id and name.
    pub contents: Mutex<Vec<(String, String)>>,
    /// Plans the importer received, in order.
    pub imported: Mutex<Vec<(String, WriteMode)>>,
    hold: AtomicBool,
    release: Notify,
}

impl FakeArchive {
    /// Makes the next writes stop after the first progress event until [`Self::release`].
    pub fn hold_writes(&self) {
        self.hold.store(true, Ordering::SeqCst);
    }

    /// Lets held writes finish.
    pub fn release(&self) {
        self.hold.store(false, Ordering::SeqCst);
        self.release.notify_waiters();
    }

    /// Scripts the projects `read_manifest` reports.
    pub fn set_contents(&self, projects: &[(&str, &str)]) {
        *self.contents.lock().unwrap_or_else(PoisonError::into_inner) = projects
            .iter()
            .map(|(id, name)| ((*id).to_owned(), (*name).to_owned()))
            .collect();
    }

    /// Builds the daemon-side bundle with this double behind every port.
    #[must_use]
    pub fn deps(
        self: &Arc<Self>,
        secrets: Arc<dyn kas_app::ports::SecretRepo>,
        scanner: Arc<dyn kas_app::ports::FolderScanner>,
        bus: Arc<dyn kas_app::EventBus>,
    ) -> ArchiveDeps {
        ArchiveDeps {
            sink: Arc::clone(self) as _,
            source: Arc::clone(self) as _,
            unpacker: Arc::clone(self) as _,
            secrets,
            redaction: None,
            origin: ArchiveOrigin {
                device_name: "test-device".to_owned(),
                os: "linux".to_owned(),
            },
            importer: Arc::clone(self) as _,
            cloner: Arc::clone(self) as _,
            scanner,
            bus: Some(bus),
        }
    }

    fn manifest(&self) -> ArchiveManifest {
        let contents = self.contents.lock().unwrap_or_else(PoisonError::into_inner);
        ArchiveManifest {
            format: kas_app::ports::ARCHIVE_FORMAT.to_owned(),
            format_version: kas_app::ports::ARCHIVE_FORMAT_VERSION,
            app_version: "0.0.0".to_owned(),
            exported_at: "2026-01-01T00:00:00Z".to_owned(),
            source: ArchiveOrigin {
                device_name: "test-device".to_owned(),
                os: "linux".to_owned(),
            },
            kind: "projects".to_owned(),
            projects: contents
                .iter()
                .map(|(id, name)| ManifestProject {
                    id: id.clone(),
                    name: name.clone(),
                    dir: format!("projects/{id}/"),
                    entities: BTreeMap::new(),
                })
                .collect(),
            options: ArchiveOptions::default(),
        }
    }
}

#[async_trait::async_trait]
impl ArchiveSink for FakeArchive {
    async fn write(
        &self,
        plan: &ArchivePlan,
        progress: ProgressFn<'_>,
    ) -> AppResult<ArchiveManifest> {
        self.write_cancellable(plan, progress, &CancelFlag::new())
            .await
    }

    async fn write_cancellable(
        &self,
        plan: &ArchivePlan,
        progress: ProgressFn<'_>,
        cancel: &CancelFlag,
    ) -> AppResult<ArchiveManifest> {
        std::fs::write(&plan.path, b"partial").map_err(|err| AppError::Runtime(err.to_string()))?;
        for project in &plan.projects {
            progress(ExportProgress {
                project: project.id,
                entity: "tasks.jsonl".to_owned(),
                rows: 1,
            });
            while self.hold.load(Ordering::SeqCst) {
                if cancel.is_cancelled() {
                    return Err(AppError::Cancelled("export cancelled".to_owned()));
                }
                let _ = tokio::time::timeout(
                    std::time::Duration::from_millis(20),
                    self.release.notified(),
                )
                .await;
            }
        }
        let mut manifest = self.manifest();
        manifest.projects = plan
            .projects
            .iter()
            .map(|project| ManifestProject {
                id: project.id.to_string(),
                name: project.name.clone(),
                dir: format!("projects/{}/", project.id),
                entities: BTreeMap::new(),
            })
            .collect();
        Ok(manifest)
    }
}

#[async_trait::async_trait]
impl ArchiveUnpacker for FakeArchive {
    async fn unpack(&self, archive: &Path) -> AppResult<UnpackedArchive> {
        if !archive.is_file() {
            return Err(AppError::Validation(format!(
                "Not an archive: {}",
                archive.display()
            )));
        }
        let dir = std::env::temp_dir().join(format!("kas-fake-unpack-{}", uuid_like()));
        std::fs::create_dir_all(&dir).map_err(|err| AppError::Runtime(err.to_string()))?;
        Ok(UnpackedArchive::new(dir))
    }
}

#[async_trait::async_trait]
impl ArchiveSource for FakeArchive {
    async fn read_manifest(&self, _dir: &Path) -> AppResult<ArchiveManifest> {
        Ok(self.manifest())
    }

    async fn verify(&self, _dir: &Path, _manifest: &ArchiveManifest) -> AppResult<()> {
        Ok(())
    }

    async fn scan_project(&self, _dir: &Path, project: &ManifestProject) -> AppResult<ProjectScan> {
        Ok(ProjectScan {
            project: json!({
                "repos": [{
                    "name": "api",
                    "remote": "git@example.com:o/api.git",
                    "original_path": format!("/nowhere/{}", project.name),
                }]
            }),
            ..ProjectScan::default()
        })
    }
}

#[async_trait::async_trait]
impl ArchiveImport for FakeArchive {
    async fn import_project(
        &self,
        _dir: &Path,
        project: &ManifestProject,
        plan: &ProjectImportPlan,
    ) -> AppResult<ProjectImported> {
        self.imported
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((project.id.clone(), plan.mode));
        let id = ProjectId::from_str(&project.id)
            .map_err(|err| AppError::Validation(err.to_string()))?;
        Ok(ProjectImported {
            project: id,
            inserted: BTreeMap::from([("tasks.jsonl".to_owned(), 2)]),
            kept: BTreeMap::new(),
            repos: Vec::new(),
            secrets_missing: std::collections::BTreeSet::new(),
            warnings: Vec::new(),
        })
    }
}

#[async_trait::async_trait]
impl RepoCloner for FakeArchive {
    async fn clone_repo(&self, _url: &str, _into: &Path) -> AppResult<()> {
        Ok(())
    }
}

fn uuid_like() -> String {
    use std::sync::atomic::AtomicU64;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    )
}
