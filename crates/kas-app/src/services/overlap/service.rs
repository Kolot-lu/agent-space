//! [`OverlapService`]: compute overlapping task pairs and warn the coordinator.

use super::live::assignee_live_paths;
use super::note::overlaps_note;
use crate::services::coordinator_note::note_coordinator;
use crate::services::lock;
use crate::services::lookup::load_project;
use crate::{AppEvent, AppResult, Deps, MessageDeliverer};
use kas_domain::{
    AgentId, Project, ProjectId, RepoPath, Task, TaskId, TaskStatus, format_repo_path,
    overlapping_repo_paths, parse_repo_path,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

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
    assignee: Option<AgentId>,
    title: String,
    paths: Vec<(kas_domain::RepoId, String)>,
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
        let loaded = load_project(&self.deps, project).await?;
        let tasks = self.deps.tasks.list_by_project(project).await?;
        let mut active = Vec::new();
        for task in tasks {
            if let Some(paths) = self.task_paths(&loaded, &task).await {
                active.push(ActivePaths {
                    id: task.id(),
                    assignee: task.assignee(),
                    title: task.title().as_str().to_owned(),
                    paths,
                });
            }
        }
        Ok(pairs(&loaded, &active))
    }

    async fn task_paths(
        &self,
        project: &Project,
        task: &Task,
    ) -> Option<Vec<(kas_domain::RepoId, String)>> {
        if !is_active(task) {
            return None;
        }
        task.assignee()?;
        let mut paths = spec_repo_paths(project, &task.spec().files);
        match assignee_live_paths(&self.deps, task).await {
            Ok(Some(live)) => paths.extend(live),
            Ok(None) | Err(_) => return None,
        }
        Some(paths)
    }

    async fn warn_new_or_grown(&self, project: ProjectId, current: &[Overlap]) {
        let mut warned = lock(&self.warned)
            .get(&project)
            .cloned()
            .unwrap_or_default();
        let mut fresh = Vec::new();
        for overlap in current {
            let key = (overlap.task_a, overlap.task_b);
            if warned
                .get(&key)
                .is_none_or(|old| gained_paths(old, &overlap.paths))
            {
                fresh.push(overlap);
            }
            // A pair stays known while it is out of sight (a git error, a task that waits
            // for review), so it is not announced again when it comes back unchanged.
            warned.entry(key).or_default().extend(overlap.paths.clone());
        }
        lock(&self.warned).insert(project, warned);
        if fresh.is_empty() {
            return;
        }
        note_coordinator(
            self.deps.agents.as_ref(),
            self.deliverer.as_ref(),
            project,
            overlaps_note(&fresh),
            "overlap",
        )
        .await;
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

fn spec_repo_paths(project: &Project, files: &[String]) -> Vec<(kas_domain::RepoId, String)> {
    files
        .iter()
        .filter_map(|file| {
            parse_repo_path(project, file)
                .ok()
                .map(|parsed| (parsed.repo, parsed.path))
        })
        .collect()
}

fn is_active(task: &Task) -> bool {
    matches!(task.status(), TaskStatus::InProgress | TaskStatus::Review)
}

fn pairs(project: &Project, active: &[ActivePaths]) -> Vec<Overlap> {
    let mut overlaps = Vec::new();
    for (index, left) in active.iter().enumerate() {
        for right in active.iter().skip(index + 1) {
            if let Some(overlap) = pair(project, left, right) {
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

fn pair(project: &Project, left: &ActivePaths, right: &ActivePaths) -> Option<Overlap> {
    // One agent's tasks share its branch, so they cannot conflict.
    if left.assignee == right.assignee {
        return None;
    }
    let hits = overlapping_repo_paths(&left.paths, &right.paths);
    if hits.is_empty() {
        return None;
    }
    let paths = hits
        .into_iter()
        .map(|(repo, path)| format_repo_path(project, &RepoPath { repo, path }))
        .collect();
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
