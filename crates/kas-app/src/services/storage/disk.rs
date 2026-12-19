//! Per-volume free-space sampling, warn notes and pause effects.

use super::StorageService;
use super::resolve_zone;
use crate::AppEvent;
use crate::ports::DeviceProfile;
use crate::services::resources::{DiskLevel, disk_free_percent, disk_level};
use kas_domain::{Actor, AgentKind, CleanupRequest, Project, ProjectId};
use std::path::PathBuf;
use std::sync::MutexGuard;

/// Last sampled level and free percent for one project volume.
#[derive(Clone, Copy)]
pub(super) struct ProjectDisk {
    pub(super) level: DiskLevel,
    pub(super) free_percent: u8,
}

struct VolumeGroup {
    path: PathBuf,
    projects: Vec<Project>,
    previous: DiskLevel,
}

impl StorageService {
    /// Samples every project-zone volume and applies warn/pause effects on crossings.
    ///
    /// Not gated by the background governor: the sample is cheap and must run while busy.
    pub async fn check_disk(&self) {
        let Ok(projects) = self.deps.projects.list().await else {
            return;
        };
        for group in self.group_by_volume(&projects) {
            self.check_volume(group).await;
        }
    }

    /// True when the project's volume is currently paused for low disk space.
    #[must_use]
    pub fn disk_paused(&self, project: ProjectId) -> bool {
        matches!(
            lock(&self.disk).get(&project).map(|state| state.level),
            Some(DiskLevel::Pause)
        )
    }

    /// Last sampled free-space percent for `project`, or `0` when unknown.
    #[must_use]
    pub fn disk_free_percent(&self, project: ProjectId) -> u8 {
        lock(&self.disk)
            .get(&project)
            .map_or(0, |state| state.free_percent)
    }

    fn publish_projects(&self, projects: &[Project]) {
        for project in projects {
            self.deps.bus.publish(AppEvent::StorageChanged {
                project: project.id(),
            });
        }
    }

    fn group_by_volume(&self, projects: &[Project]) -> Vec<VolumeGroup> {
        let mut groups: Vec<VolumeGroup> = Vec::new();
        for project in projects {
            let path = sample_path(project);
            if let Some(group) = groups
                .iter_mut()
                .find(|group| !self.deps.scanner.different_volume(&group.path, &path))
            {
                group.projects.push(project.clone());
                continue;
            }
            groups.push(VolumeGroup {
                path,
                projects: vec![project.clone()],
                previous: DiskLevel::Ok,
            });
        }
        let previous = lock(&self.disk);
        for group in &mut groups {
            group.previous = group
                .projects
                .iter()
                .filter_map(|project| previous.get(&project.id()).map(|state| state.level))
                .max_by_key(|level| severity(*level))
                .unwrap_or(DiskLevel::Ok);
        }
        groups
    }

    async fn check_volume(&self, group: VolumeGroup) {
        let (free, total) = self.deps.scanner.volume_space(&group.path).await;
        let profile = self.deps.governor.budget().profile;
        let level = disk_level(profile, free, total, group.previous);
        self.store_volume(&group.projects, level, disk_free_percent(free, total));
        if level == group.previous {
            return;
        }
        self.publish_projects(&group.projects);
        if matches!((group.previous, level), (DiskLevel::Ok, DiskLevel::Warn)) {
            self.warn_volume(&group.projects, free, disk_free_percent(free, total))
                .await;
        }
        if matches!(level, DiskLevel::Pause) {
            self.pause_volume(&group, free, disk_free_percent(free, total))
                .await;
            let (free, total) = self.deps.scanner.volume_space(&group.path).await;
            let recovered = disk_level(profile, free, total, DiskLevel::Pause);
            self.store_volume(&group.projects, recovered, disk_free_percent(free, total));
            if recovered != level {
                self.publish_projects(&group.projects);
            }
        }
    }

    fn store_volume(&self, projects: &[Project], level: DiskLevel, free_percent: u8) {
        let mut disk = lock(&self.disk);
        for project in projects {
            disk.insert(
                project.id(),
                ProjectDisk {
                    level,
                    free_percent,
                },
            );
        }
    }

    async fn warn_volume(&self, projects: &[Project], free: u64, percent: u8) {
        for project in projects {
            let (zone_free, zone_auto) = self.zone_sums(project.id());
            let body = format!(
                "Disk space is low: {} free ({percent} %). Project zone has {} free and {} auto. Use cleanup_storage or free space.",
                format_bytes(free),
                format_bytes(zone_free),
                format_bytes(zone_auto)
            );
            self.note_coordinator(project.id(), body).await;
        }
    }

    async fn pause_volume(&self, group: &VolumeGroup, free: u64, percent: u8) {
        if self.deps.governor.budget().profile == DeviceProfile::Dedicated {
            self.cleanup_volume(&group.projects).await;
            return;
        }
        let listing = self.freed_listing(&group.projects);
        for project in &group.projects {
            let body = format!(
                "Disk space is critically low: {} free ({percent} %). Cleanup would free: {listing}. No files were deleted. Use cleanup_storage or free space.",
                format_bytes(free)
            );
            self.note_coordinator(project.id(), body).await;
        }
    }

    async fn cleanup_volume(&self, projects: &[Project]) {
        for project in projects {
            match self
                .cleanup(
                    project.id(),
                    CleanupRequest::AllFreeAndAuto,
                    Actor::User,
                    true,
                )
                .await
            {
                Ok(outcome) => {
                    self.record_auto_cleanup(project.id(), outcome.freed_bytes);
                    tracing::info!(
                        project = %project.id(),
                        bytes = outcome.freed_bytes,
                        actor = "auto",
                        "disk pause cleanup"
                    );
                }
                Err(err) => tracing::warn!(
                    project = %project.id(),
                    %err,
                    "disk pause cleanup failed"
                ),
            }
        }
    }

    fn freed_listing(&self, projects: &[Project]) -> String {
        projects
            .iter()
            .map(|project| {
                let (free, auto) = self.zone_sums(project.id());
                format!(
                    "{} {} free + {} auto",
                    project.name().as_str(),
                    format_bytes(free),
                    format_bytes(auto)
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn zone_sums(&self, project: ProjectId) -> (u64, u64) {
        self.cached(project)
            .map_or((0, 0), |report| (report.free_bytes, report.auto_bytes))
    }

    async fn note_coordinator(&self, project: ProjectId, body: String) {
        let Ok(agents) = self.deps.agents.list_by_project(project).await else {
            return;
        };
        let Some(coord) = agents
            .into_iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator)
        else {
            return;
        };
        let agent = coord.id();
        if let Err(err) = self.deps.deliverer.deliver_inbox_prompt(agent, body).await {
            tracing::warn!(%agent, %err, "disk note delivery failed");
        }
    }
}

pub(super) fn sample_path(project: &Project) -> PathBuf {
    let zone = resolve_zone(project);
    if zone.exists() {
        zone
    } else {
        project.root().to_path_buf()
    }
}

fn format_bytes(bytes: u64) -> String {
    let whole = bytes / (1 << 30);
    let tenth = (bytes % (1 << 30)).saturating_mul(10) / (1 << 30);
    format!("{whole}.{tenth} GB")
}

fn severity(level: DiskLevel) -> u8 {
    match level {
        DiskLevel::Ok => 0,
        DiskLevel::Warn => 1,
        DiskLevel::Pause => 2,
    }
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
