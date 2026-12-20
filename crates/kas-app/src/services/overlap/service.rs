//! [`OverlapService`]: compute overlapping task pairs and warn the coordinator.

use super::note::overlap_note;
use crate::services::agent_worktree::{WorktreeResolution, resolve_agent_worktree};
use crate::services::coordinator_note::note_coordinator;
use crate::services::lookup::load_project;
use crate::{AppEvent, AppResult, Deps, MessageDeliverer};
use kas_domain::{ProjectId, Task, TaskId, TaskStatus, overlapping_paths};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

/// One overlapping pair of active tasks and the shared paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlap {
    /// Lower task id of the pair.
    pub task_a: TaskId,
    /// Higher task id of the pair.
    pub task_b: TaskId,
    /// Title of [`Self::task_a`].
    pub title_a: String,
    /// Title of [`Self::task_b`].
    pub title_b: String,
    /// Shared paths, sorted and unique.
    pub paths: Vec<String>,
}

struct ActivePaths {
    id: TaskId,
    title: String,
    paths: Vec<String>,
}

type PairKey = (TaskId, TaskId);
type WarnedPairs = HashMap<PairKey, Vec<String>>;

/// Detects overlapping active tasks and notes the coordinator.
pub struct OverlapService {
    deps: Deps,
    deliverer: Arc<dyn MessageDeliverer>,
    warned: Mutex<HashMap<ProjectId, WarnedPairs>>,
    last: Mutex<HashMap<ProjectId, Vec<Overlap>>>,
}

impl OverlapService {
    /// Builds a service over shared deps and the coordinator deliverer.
    #[must_use]
    pub fn new(deps: Deps, deliverer: Arc<dyn MessageDeliverer>) -> Arc<Self> {
        Arc::new(Self {
            deps,
            deliverer,
            warned: Mutex::new(HashMap::new()),
            last: Mutex::new(HashMap::new()),
        })
    }

    /// Current overlapping pairs for `project`, sorted with `task_a < task_b`.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the project is missing, or
    /// storage failures listing tasks.
    pub async fn overlaps(&self, project: ProjectId) -> AppResult<Vec<Overlap>> {
        load_project(&self.deps, project).await?;
        self.compute(project).await
    }

    /// Recomputes overlaps, notes the coordinator for new or grown pairs, and
    /// publishes [`AppEvent::OverlapsChanged`] when the set changes.
    ///
    /// # Errors
    /// Returns the same failures as [`Self::overlaps`]. A git error on one
    /// worktree is logged and that task is skipped.
    pub async fn check(&self, project: ProjectId) -> AppResult<()> {
        let current = self.overlaps(project).await?;
        self.warn_new_or_grown(project, &current).await;
        self.publish_if_changed(project, current);
        Ok(())
    }

    async fn compute(&self, project: ProjectId) -> AppResult<Vec<Overlap>> {
        let tasks = self.deps.tasks.list_by_project(project).await?;
        let mut active = Vec::new();
        for task in tasks {
            if let Some(paths) = self.task_paths(&task).await {
                active.push(ActivePaths {
                    id: task.id(),
                    title: task.title().as_str().to_owned(),
                    paths,
                });
            }
        }
        Ok(pairs(&active))
    }

    async fn task_paths(&self, task: &Task) -> Option<Vec<String>> {
        if !is_active(task) {
            return None;
        }
        task.assignee()?;
        let mut paths: Vec<String> = task.spec().files.clone();
        match resolve_agent_worktree(&self.deps, task).await {
            Ok(WorktreeResolution::Worktree(resolved)) => {
                match self
                    .deps
                    .workspace
                    .changed_paths(&resolved.worktree, &resolved.default_branch)
                    .await
                {
                    Ok(live) => paths.extend(live),
                    Err(err) => {
                        tracing::warn!(
                            task = %task.id(),
                            %err,
                            "overlap check skipped task after git failure"
                        );
                        return None;
                    }
                }
            }
            Ok(WorktreeResolution::InPlace { .. } | WorktreeResolution::NoAssignee) => {}
            Err(err) => {
                tracing::warn!(
                    task = %task.id(),
                    %err,
                    "overlap check skipped task; worktree resolve failed"
                );
                return None;
            }
        }
        Some(paths)
    }

    async fn warn_new_or_grown(&self, project: ProjectId, current: &[Overlap]) {
        let snapshot = lock(&self.warned)
            .get(&project)
            .cloned()
            .unwrap_or_default();
        let mut next = HashMap::new();
        for overlap in current {
            let key = (overlap.task_a, overlap.task_b);
            let previous = snapshot.get(&key);
            if previous.is_none_or(|old| gained_paths(old, &overlap.paths)) {
                note_coordinator(
                    self.deps.agents.as_ref(),
                    self.deliverer.as_ref(),
                    project,
                    overlap_note(overlap),
                    "overlap",
                )
                .await;
            }
            next.insert(key, overlap.paths.clone());
        }
        lock(&self.warned).insert(project, next);
    }

    fn publish_if_changed(&self, project: ProjectId, current: Vec<Overlap>) {
        let mut last = lock(&self.last);
        let previous = last.get(&project);
        if previous.map_or(current.is_empty(), |old| old == &current) {
            return;
        }
        last.insert(project, current);
        drop(last);
        self.deps.bus.publish(AppEvent::OverlapsChanged { project });
    }
}

fn is_active(task: &Task) -> bool {
    matches!(task.status(), TaskStatus::InProgress | TaskStatus::Review)
}

fn pairs(active: &[ActivePaths]) -> Vec<Overlap> {
    let mut overlaps = Vec::new();
    for (index, left) in active.iter().enumerate() {
        for right in active.iter().skip(index + 1) {
            if let Some(overlap) = pair(left, right) {
                overlaps.push(overlap);
            }
        }
    }
    overlaps.sort_by(|left, right| {
        left.task_a
            .cmp(&right.task_a)
            .then(left.task_b.cmp(&right.task_b))
    });
    overlaps
}

fn pair(left: &ActivePaths, right: &ActivePaths) -> Option<Overlap> {
    let paths = overlapping_paths(&left.paths, &right.paths);
    if paths.is_empty() {
        return None;
    }
    let (first, second) = if left.id < right.id {
        (left, right)
    } else {
        (right, left)
    };
    Some(Overlap {
        task_a: first.id,
        task_b: second.id,
        title_a: first.title.clone(),
        title_b: second.title.clone(),
        paths,
    })
}

fn gained_paths(previous: &[String], current: &[String]) -> bool {
    let known: HashSet<&String> = previous.iter().collect();
    current.iter().any(|path| !known.contains(path))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
