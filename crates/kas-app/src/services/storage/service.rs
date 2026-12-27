//! [`StorageService`]: zone root, cached reports, cleanup and auto removal.

use super::cleanup::{run_auto, run_cleanup};
use super::disk::ProjectDisk;
use super::scan::scan_project;
use super::zone::ensure_zone;
use crate::ports::{
    AgentRepo, BackgroundGate, Clock, MessageDeliverer, ProjectRepo, StorageMarks, StorageScanner,
    Workspace,
};
use crate::services::lock;
use crate::services::resources::ResourceGovernor;
use crate::{AppError, AppEvent, AppResult, EventBus};
use kas_domain::{Actor, CleanupOutcome, CleanupRequest, Project, ProjectId, StorageReport};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use time::OffsetDateTime;

/// Ports [`StorageService`] needs.
#[derive(Clone)]
pub struct StorageDeps {
    /// Project persistence.
    pub projects: Arc<dyn ProjectRepo>,
    /// Agent persistence (attached worktrees, temp in-use).
    pub agents: Arc<dyn AgentRepo>,
    /// Worktree create/remove.
    pub workspace: Arc<dyn Workspace>,
    /// Disk walk and safe removal.
    pub scanner: Arc<dyn StorageScanner>,
    /// Auto timers and approval requests.
    pub marks: Arc<dyn StorageMarks>,
    /// Clock for scans, Auto timers and artifact age.
    pub clock: Arc<dyn Clock>,
    /// Application event bus.
    pub bus: Arc<dyn EventBus>,
    /// Background gate (`Paused` skips a cycle).
    pub governor: Arc<ResourceGovernor>,
    /// App data directory; legacy worktrees live under `<data_dir>/worktrees`.
    pub data_dir: PathBuf,
    /// Coordinator notes for disk warn/pause (same path as command notices).
    pub deliverer: Arc<dyn MessageDeliverer>,
}

/// Owns the project storage zone, cached reports and cleanup.
pub struct StorageService {
    pub(super) deps: StorageDeps,
    pub(super) reports: Mutex<HashMap<ProjectId, StorageReport>>,
    pub(super) scanning: Mutex<HashSet<ProjectId>>,
    pub(super) disk: Mutex<HashMap<ProjectId, ProjectDisk>>,
    pub(super) last_cleanup: Mutex<HashMap<ProjectId, super::screen::LastAutoCleanup>>,
    pub(super) run_logs: Mutex<Option<Arc<dyn crate::ports::RunLogStore>>>,
    pub(super) build: super::budget::BuildState,
    self_weak: Weak<Self>,
}

impl StorageService {
    /// Builds a shared service over `deps`.
    #[must_use]
    pub fn new(deps: StorageDeps) -> Arc<Self> {
        Arc::new_cyclic(|weak| Self {
            deps,
            reports: Mutex::new(HashMap::new()),
            scanning: Mutex::new(HashSet::new()),
            disk: Mutex::new(HashMap::new()),
            last_cleanup: Mutex::new(HashMap::new()),
            run_logs: Mutex::new(None),
            build: super::budget::BuildState::default(),
            self_weak: weak.clone(),
        })
    }

    /// Binds the command run-log store so scans list the "command logs" category.
    pub fn bind_run_logs(&self, store: Arc<dyn crate::ports::RunLogStore>) {
        *lock(&self.run_logs) = Some(store);
    }

    /// Resolves the zone (`storage_path` or `<root>/.kas`) and ensures the folder,
    /// `.gitignore` (`*`) and `README.txt` exist. Never edits files outside the zone.
    ///
    /// # Errors
    /// Runtime failures when the zone cannot be created.
    pub async fn zone_root(&self, project: &Project) -> AppResult<PathBuf> {
        let root = resolve_zone(project);
        ensure_zone(&root).await?;
        if self.deps.scanner.different_volume(project.root(), &root) {
            tracing::warn!(
                project = %project.id(),
                zone = %root.display(),
                "project storage zone is on a different volume from the project root"
            );
        }
        Ok(root)
    }

    /// Creates `<zone>/tmp/<agent>` and returns that path.
    ///
    /// # Errors
    /// Zone or directory creation failures.
    pub async fn ensure_tmp(&self, project: &Project, agent: &str) -> AppResult<PathBuf> {
        let zone = self.zone_root(project).await?;
        let tmp = zone.join("tmp").join(agent);
        self.deps.scanner.ensure_dir(&tmp).await?;
        Ok(tmp)
    }

    /// Cached report for `project`, if a scan has stored one.
    ///
    /// Never schedules a scan. Returns `None` when the project has never been scanned
    /// (or the last scan has not finished storing a report).
    #[must_use]
    pub fn cached_report(&self, project: ProjectId) -> Option<StorageReport> {
        self.cached(project)
    }

    /// Cached report. A never-scanned project schedules a scan and returns an empty
    /// report with `scanning: true`. Never walks the disk on this path.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project is missing.
    pub async fn report(&self, project: ProjectId) -> AppResult<StorageReport> {
        let entity = self.load_project(project).await?;
        let root = resolve_zone(&entity);
        if let Some(cached) = self.cached(project) {
            return Ok(cached);
        }
        self.schedule_scan(project);
        Ok(StorageReport::scanning(
            project,
            root,
            self.deps.clock.now(),
        ))
    }

    /// Walks the disk and replaces the cached report. Used by the background job.
    ///
    /// # Errors
    /// Project missing, scan or mark failures.
    pub async fn scan_now(&self, project: ProjectId) -> AppResult<StorageReport> {
        let result = scan_project(self, project).await;
        self.clear_scanning(project);
        let report = result?;
        self.store_report(report.clone());
        self.deps.bus.publish(AppEvent::StorageChanged { project });
        Ok(report)
    }

    /// Removes items according to the contract actor rules.
    ///
    /// # Errors
    /// Validation, missing project, or runtime/storage failures.
    pub async fn cleanup(
        &self,
        project: ProjectId,
        request: CleanupRequest,
        by: Actor,
        confirmed: bool,
    ) -> AppResult<CleanupOutcome> {
        run_cleanup(self, project, request, by, confirmed).await
    }

    /// Removes Auto items older than 24 h and Free artifacts older than 7 days.
    ///
    /// # Errors
    /// Scan, cleanup or storage failures.
    pub async fn auto_cleanup(&self, project: ProjectId) -> AppResult<CleanupOutcome> {
        run_auto(self, project).await
    }

    /// Scans every project when the background gate is running.
    pub async fn scan_all(&self) {
        let Some(projects) = self.running_projects().await else {
            return;
        };
        for project in projects {
            if let Err(err) = self.scan_now(project.id()).await {
                tracing::warn!(project = %project.id(), %err, "storage scan failed");
            }
        }
    }

    /// Runs auto cleanup for every project when the background gate is running.
    pub async fn auto_all(&self) {
        let Some(projects) = self.running_projects().await else {
            return;
        };
        for id in projects.into_iter().map(|project| project.id()) {
            match self.auto_cleanup(id).await {
                Ok(_) => {}
                Err(err) => tracing::warn!(project = %id, %err, "storage auto cleanup failed"),
            }
        }
    }

    async fn running_projects(&self) -> Option<Vec<Project>> {
        if self.paused() {
            return None;
        }
        self.deps.projects.list().await.ok()
    }

    /// Schedules a background scan without walking on the caller.
    pub fn schedule_scan(&self, project: ProjectId) {
        if !self.try_begin_scan(project) {
            return;
        }
        let Some(this) = self.self_weak.upgrade() else {
            self.clear_scanning(project);
            return;
        };
        tokio::spawn(async move {
            if let Err(err) = this.scan_now(project).await {
                tracing::warn!(%project, %err, "scheduled storage scan failed");
            }
        });
    }

    pub(super) fn cached_fresh(&self, project: ProjectId) -> Option<StorageReport> {
        let report = self.cached(project)?;
        if report.scanning {
            return None;
        }
        let age = self.now() - report.scanned_at;
        (age < time::Duration::minutes(1)).then_some(report)
    }

    pub(super) async fn load_project(&self, id: ProjectId) -> AppResult<Project> {
        self.deps.projects.get(id).await?.ok_or(AppError::NotFound {
            entity: "project",
            id: id.to_string(),
        })
    }

    pub(super) fn cached(&self, project: ProjectId) -> Option<StorageReport> {
        lock(&self.reports).get(&project).cloned()
    }

    pub(super) fn store_report(&self, report: StorageReport) {
        let project = report.project;
        lock(&self.reports).insert(project, report);
        self.clear_scanning(project);
    }

    fn clear_scanning(&self, project: ProjectId) {
        lock(&self.scanning).remove(&project);
    }

    pub(super) fn upgrade(&self) -> Option<Arc<Self>> {
        self.self_weak.upgrade()
    }

    pub(super) fn now(&self) -> OffsetDateTime {
        self.deps.clock.now()
    }

    pub(super) fn legacy_dir(&self, project: ProjectId) -> PathBuf {
        self.deps
            .data_dir
            .join("worktrees")
            .join(project.to_string())
    }

    fn paused(&self) -> bool {
        matches!(
            self.deps.governor.background(),
            BackgroundGate::Paused { .. }
        )
    }
}

/// Zone path without creating it.
#[must_use]
pub fn resolve_zone(project: &Project) -> PathBuf {
    project
        .storage_path()
        .map_or_else(|| project.root().join(".kas"), Path::to_path_buf)
}
