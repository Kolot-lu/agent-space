//! Storage-screen actions: rescan, dismiss an agent's request, disk banner.

use super::StorageService;
use super::resolve_zone;
use crate::services::lock;
use crate::services::resources::{DiskLevel, disk_free_percent, disk_needed_bytes};
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{ProjectId, StorageItem, StorageItemId, StorageReport};
use std::path::PathBuf;
use time::OffsetDateTime;

/// Last Dedicated pause cleanup that freed space for one project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastAutoCleanup {
    /// When the cleanup finished.
    pub at: OffsetDateTime,
    /// Bytes freed for this project.
    pub freed_bytes: u64,
}

impl StorageService {
    /// Walks the disk unless a scan is already running for `project`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project is missing, or scan failures.
    pub async fn rescan(&self, project: ProjectId) -> AppResult<StorageReport> {
        let entity = self.load_project(project).await?;
        let root = resolve_zone(&entity);
        if !self.try_begin_scan(project) {
            return Ok(self.report_while_scanning(project, root));
        }
        self.scan_now(project).await
    }

    /// Clears an agent's removal request for `item` and updates the cached report.
    ///
    /// Unknown item → [`AppError::NotFound`]. An item without a request is a no-op.
    ///
    /// # Errors
    /// Missing project or item, or mark-store failures.
    pub async fn dismiss_request(
        &self,
        project: ProjectId,
        item: StorageItemId,
    ) -> AppResult<StorageReport> {
        self.load_project(project).await?;
        let Some(mut report) = self.cached(project) else {
            return Err(missing_item(item));
        };
        let Some(found) = find_item(&report.items, item) else {
            return Err(missing_item(item));
        };
        if found.approval_requested_by.is_none() {
            return Ok(report);
        }
        self.deps
            .marks
            .clear_approval(project, &found.rel_path)
            .await?;
        clear_flag(&mut report.items, item);
        self.replace_cached(report.clone());
        self.deps.bus.publish(AppEvent::StorageChanged { project });
        Ok(report)
    }

    /// Last sampled disk level, or [`DiskLevel::Ok`] when no check has run.
    #[must_use]
    pub fn disk_level(&self, project: ProjectId) -> DiskLevel {
        lock(&self.disk)
            .get(&project)
            .map_or(DiskLevel::Ok, |state| state.level)
    }

    /// Banner disk state: stored level and percent plus the free bytes needed to leave
    /// that level, or `ok` with the volume's real percent when nothing was sampled yet.
    pub async fn disk_banner(&self, project: ProjectId) -> (DiskLevel, u8, u64) {
        let stored = lock(&self.disk).get(&project).copied();
        if let Some(state) = stored {
            let profile = self.deps.governor.budget().profile;
            let needed = disk_needed_bytes(profile, state.level, state.total_bytes);
            return (state.level, state.free_percent, needed);
        }
        let (level, percent) = self.unsampled_banner(project).await;
        (level, percent, 0)
    }

    /// In-memory last Dedicated pause cleanup for `project`, if any.
    #[must_use]
    pub fn last_auto_cleanup(&self, project: ProjectId) -> Option<LastAutoCleanup> {
        lock(&self.last_cleanup).get(&project).copied()
    }

    pub(super) fn try_begin_scan(&self, project: ProjectId) -> bool {
        lock(&self.scanning).insert(project)
    }

    pub(super) fn report_while_scanning(&self, project: ProjectId, root: PathBuf) -> StorageReport {
        if let Some(mut report) = self.cached(project) {
            report.scanning = true;
            return report;
        }
        StorageReport::scanning(project, root, self.now())
    }

    pub(super) fn replace_cached(&self, report: StorageReport) {
        lock(&self.reports).insert(report.project, report);
    }

    pub(super) fn record_auto_cleanup(&self, project: ProjectId, freed_bytes: u64) {
        if freed_bytes == 0 {
            return;
        }
        lock(&self.last_cleanup).insert(
            project,
            LastAutoCleanup {
                at: self.now(),
                freed_bytes,
            },
        );
    }

    async fn unsampled_banner(&self, project: ProjectId) -> (DiskLevel, u8) {
        let Ok(entity) = self.load_project(project).await else {
            return (DiskLevel::Ok, 0);
        };
        let path = super::disk::sample_path(&entity);
        let (free, total) = self.deps.scanner.volume_space(&path).await;
        if total > 0 {
            return (DiskLevel::Ok, disk_free_percent(free, total));
        }
        let percent = self.cached(project).map_or(0, |report| {
            disk_free_percent(report.volume_free_bytes, report.volume_total_bytes)
        });
        (DiskLevel::Ok, percent)
    }
}

fn missing_item(item: StorageItemId) -> AppError {
    AppError::NotFound {
        entity: "storage item",
        id: item.to_string(),
    }
}

fn find_item(items: &[StorageItem], id: StorageItemId) -> Option<StorageItem> {
    for item in items {
        if item.id == id {
            return Some(item.clone());
        }
        if let Some(found) = find_item(&item.children, id) {
            return Some(found);
        }
    }
    None
}

fn clear_flag(items: &mut [StorageItem], id: StorageItemId) {
    for item in items {
        if item.id == id {
            item.approval_requested_by = None;
            return;
        }
        clear_flag(&mut item.children, id);
    }
}
