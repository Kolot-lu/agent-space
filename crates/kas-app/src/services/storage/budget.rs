//! Keeps build output in agent worktrees within the device budget.

use super::StorageService;
use super::budget_candidates::Candidate;
use super::screen::LastAutoCleanup;
use crate::ports::{ServingAgents, SettingsRepo, WorktreeUse};
use crate::services::coordinator_note::note_coordinator;
use crate::services::lock;
use crate::{AppError, AppResult};
use kas_domain::{
    AgentId, ProjectId, StorageItem, build_total_target, default_build_budget, free_target,
    low_free_line,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, Weak};

/// What the Storage screen shows about build output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildOutput {
    /// Build output of this project's agent worktrees.
    pub bytes: u64,
    /// Build output of every project's agent worktrees.
    pub device_bytes: u64,
    /// The budget for [`Self::device_bytes`].
    pub budget_bytes: u64,
    /// The user has not set a budget of their own.
    pub budget_is_default: bool,
    /// The last time build output of this project was freed to keep the budget.
    pub last_freed: Option<LastAutoCleanup>,
}

#[derive(Default)]
pub(super) struct BuildState {
    pub(super) serving: Mutex<Option<Weak<dyn ServingAgents>>>,
    /// Removed directories each agent has not been told about yet.
    pub(super) notes: Mutex<HashMap<AgentId, Vec<String>>>,
    settings: Mutex<Option<Arc<dyn SettingsRepo>>>,
    pub(super) worktree_use: Mutex<Option<Weak<dyn WorktreeUse>>>,
    /// One pass at a time; a second caller does not wait.
    pub(super) pass: tokio::sync::Mutex<()>,
    /// Moved aside and still being deleted, by the volume path it was on.
    pub(super) deleting: Mutex<HashMap<u64, (PathBuf, u64)>>,
    pub(super) next_deletion: AtomicU64,
    /// The coordinator was told that nothing can be freed; reset when that changes.
    stuck: Mutex<bool>,
    pub(super) last_freed: Mutex<HashMap<ProjectId, LastAutoCleanup>>,
}

/// One volume holding project zones.
struct Volume {
    path: PathBuf,
    projects: HashSet<ProjectId>,
    free: u64,
    total: u64,
    low: bool,
}

impl StorageService {
    /// Binds the store of the user's budget. Without one the default applies.
    pub fn bind_build_budget_store(&self, settings: Arc<dyn SettingsRepo>) {
        *lock(&self.build.settings) = Some(settings);
    }

    /// Binds the command queue, whose worktrees are never freed. Without one none is in use.
    pub fn bind_worktree_use(&self, commands: Weak<dyn WorktreeUse>) {
        *lock(&self.build.worktree_use) = Some(commands);
    }

    /// Binds the source of agents with a running server, whose worktrees are never freed.
    pub fn bind_serving_agents(&self, serving: Weak<dyn ServingAgents>) {
        *lock(&self.build.serving) = Some(serving);
    }

    /// What `agent` should read before its next prompt about build output removed from its
    /// worktrees; each removal is told once.
    #[must_use]
    pub fn take_build_note(&self, agent: AgentId) -> Option<String> {
        let removed = lock(&self.build.notes).remove(&agent)?;
        Some(format!(
            "Build output was removed to save disk space: {}. The next build is a full one and \
             dependencies may need installing again; this is not a fault.",
            removed.join(", ")
        ))
    }

    /// Sets the device budget for build output, or returns to the default with `None`.
    ///
    /// # Errors
    /// [`AppError::Validation`] for zero; storage failures.
    pub async fn set_build_budget(&self, bytes: Option<u64>) -> AppResult<()> {
        if bytes == Some(0) {
            return Err(AppError::Validation("the budget must be above zero".into()));
        }
        let Some(settings) = self.budget_store() else {
            return Err(AppError::Validation("settings are not available".into()));
        };
        settings.save_build_budget(bytes).await
    }

    /// Build output figures for the Storage screen, from cached scans.
    pub async fn build_output(&self, project: ProjectId) -> BuildOutput {
        let (mut bytes, mut device_bytes, mut largest) = (0_u64, 0_u64, 0_u64);
        for report in lock(&self.reports).values() {
            let size = build_bytes(&report.items);
            device_bytes = device_bytes.saturating_add(size);
            largest = largest.max(report.volume_total_bytes);
            if report.project == project {
                bytes = size;
            }
        }
        let chosen = self.chosen_budget().await;
        BuildOutput {
            bytes,
            device_bytes,
            budget_bytes: chosen.unwrap_or_else(|| default_build_budget(largest)),
            budget_is_default: chosen.is_none(),
            last_freed: lock(&self.build.last_freed).get(&project).copied(),
        }
    }

    /// Frees build output of idle worktrees while it is over the budget or a disk is low.
    ///
    /// Works on cached scans and never walks the disk, so it is safe before a command starts.
    /// Returns the bytes freed.
    pub async fn enforce_build_budget(&self) -> u64 {
        let Ok(_pass) = self.build.pass.try_lock() else {
            return 0;
        };
        let Ok(projects) = self.deps.projects.list().await else {
            return 0;
        };
        let candidates = self.build_candidates(&projects);
        let mut volumes = self.volumes(&projects).await;
        let mut total: u64 = candidates.iter().map(|item| item.bytes).sum();
        let largest = volumes.iter().map(|volume| volume.total).max().unwrap_or(0);
        let budget = match self.chosen_budget().await {
            Some(bytes) => bytes,
            None => default_build_budget(largest),
        };
        let over = total > budget;
        if !over && volumes.iter().all(|volume| !volume.low) {
            *lock(&self.build.stuck) = false;
            return 0;
        }
        let mut freed = 0_u64;
        let mut remaining = Vec::new();
        // Over budget: in freeing order until the total is back under its target.
        for candidate in self.in_freeing_order(candidates).await {
            if over
                && total > build_total_target(budget)
                && self.free_on(&candidate, &mut volumes).await
            {
                total = total.saturating_sub(candidate.bytes);
                freed = freed.saturating_add(candidate.bytes);
            } else {
                remaining.push(candidate);
            }
        }
        // Low disk: dependencies may need the network to come back, so they go only after the
        // compiler output of every idle worktree.
        remaining.sort_by_key(|candidate| candidate.dependencies);
        for candidate in remaining {
            let needed = volumes.iter().any(|volume| {
                volume.projects.contains(&candidate.project)
                    && volume.low
                    && volume.free < free_target(volume.total)
            });
            if needed && self.free_on(&candidate, &mut volumes).await {
                total = total.saturating_sub(candidate.bytes);
                freed = freed.saturating_add(candidate.bytes);
            }
        }
        self.report_stuck(&volumes, freed, total).await;
        freed
    }

    /// Frees one candidate and counts its bytes as free on its volume.
    async fn free_on(&self, candidate: &Candidate, volumes: &mut [Volume]) -> bool {
        let volume = volumes
            .iter_mut()
            .find(|volume| volume.projects.contains(&candidate.project));
        let path = volume.as_ref().map(|volume| volume.path.clone());
        if !self.free_candidate(candidate, path).await {
            return false;
        }
        if let Some(volume) = volume {
            volume.free = volume.free.saturating_add(candidate.bytes);
        }
        true
    }

    async fn volumes(&self, projects: &[kas_domain::Project]) -> Vec<Volume> {
        let mut volumes: Vec<Volume> = Vec::new();
        for project in projects {
            let path = super::disk::sample_path(project);
            if let Some(volume) = volumes
                .iter_mut()
                .find(|volume| !self.deps.scanner.different_volume(&volume.path, &path))
            {
                volume.projects.insert(project.id());
                continue;
            }
            volumes.push(Volume {
                path,
                projects: HashSet::from([project.id()]),
                free: 0,
                total: 0,
                low: false,
            });
        }
        for volume in &mut volumes {
            let (free, total) = self.deps.scanner.volume_space(&volume.path).await;
            volume.free = free.saturating_add(self.still_deleting(&volume.path));
            volume.total = total;
            volume.low = total > 0 && volume.free < low_free_line(total);
        }
        volumes
    }

    fn still_deleting(&self, volume: &Path) -> u64 {
        lock(&self.build.deleting)
            .values()
            .filter(|(path, _)| path == volume)
            .map(|(_, bytes)| *bytes)
            .sum()
    }

    /// Tells the coordinator once when a disk is low and nothing can be freed.
    async fn report_stuck(&self, volumes: &[Volume], freed: u64, build_bytes: u64) {
        let low: Vec<&Volume> = volumes.iter().filter(|volume| volume.low).collect();
        if freed > 0 || low.is_empty() {
            *lock(&self.build.stuck) = false;
            return;
        }
        if std::mem::replace(&mut *lock(&self.build.stuck), true) {
            return;
        }
        for volume in low {
            let body = format!(
                "Disk space is low: {} free of {}, and no build output can be freed ({} is in worktrees that are in use). Free space on this disk.",
                super::disk::format_bytes(volume.free),
                super::disk::format_bytes(volume.total),
                super::disk::format_bytes(build_bytes),
            );
            for project in &volume.projects {
                note_coordinator(
                    self.deps.agents.as_ref(),
                    self.deps.deliverer.as_ref(),
                    *project,
                    body.clone(),
                    "build budget",
                )
                .await;
            }
        }
    }

    fn budget_store(&self) -> Option<Arc<dyn SettingsRepo>> {
        lock(&self.build.settings).clone()
    }

    async fn chosen_budget(&self) -> Option<u64> {
        let settings = self.budget_store()?;
        settings.load_build_budget().await.unwrap_or_else(|err| {
            tracing::warn!(%err, "could not read the build output budget");
            None
        })
    }
}

fn build_bytes(items: &[StorageItem]) -> u64 {
    super::budget_candidates::cache_items(items)
        .map(|(_, cache)| cache.bytes)
        .sum()
}
