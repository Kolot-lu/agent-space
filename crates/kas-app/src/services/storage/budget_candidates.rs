//! Build output directories that may be freed, and the order to free them in.

use super::StorageService;
use super::resolve_zone;
use crate::services::agent::is_busy_status;
use crate::services::lock;
use kas_domain::{
    Agent, AgentId, AgentStatus, Project, ProjectId, StorageItem, StorageItemKind,
    is_dependency_dir_name,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Weak;
use time::OffsetDateTime;

/// One build output directory inside an agent worktree.
pub(super) struct Candidate {
    pub(super) project: ProjectId,
    pub(super) worktree: PathBuf,
    pub(super) dir: PathBuf,
    /// Where the directory is moved to before deletion: the same volume as the worktree.
    pub(super) trash_root: PathBuf,
    pub(super) rel_path: String,
    pub(super) bytes: u64,
    /// Last use of the worktree.
    used_at: OffsetDateTime,
    /// Installed dependencies, which may need the network to come back.
    pub(super) dependencies: bool,
}

/// Worktrees of a report with each of their cache directories.
pub(super) fn cache_items(
    items: &[StorageItem],
) -> impl Iterator<Item = (&StorageItem, &StorageItem)> {
    items
        .iter()
        .filter(|item| item.kind == StorageItemKind::Worktree)
        .flat_map(|item| item.children.iter().map(move |child| (item, child)))
}

impl StorageService {
    /// Every build output directory the cached scans know, in agent worktrees only.
    pub(super) fn build_candidates(&self, projects: &[Project]) -> Vec<Candidate> {
        let reports = lock(&self.reports);
        let mut candidates = Vec::new();
        for project in projects {
            let Some(report) = reports.get(&project.id()) else {
                continue;
            };
            let zone = resolve_zone(project);
            for (worktree, cache) in cache_items(&report.items) {
                let Some(inside) = cache
                    .rel_path
                    .strip_prefix(&worktree.rel_path)
                    .and_then(|rest| rest.strip_prefix('/'))
                else {
                    continue;
                };
                let (path, trash_root) = match worktree.rel_path.strip_prefix("legacy/") {
                    Some(rest) => (
                        self.legacy_dir(project.id()).join(rest),
                        self.deps.data_dir.clone(),
                    ),
                    None => (zone.join(&worktree.rel_path), zone.clone()),
                };
                if project.repos().iter().any(|repo| repo.path() == path) {
                    continue;
                }
                candidates.push(Candidate {
                    project: project.id(),
                    dir: path.join(inside),
                    worktree: path,
                    trash_root,
                    rel_path: cache.rel_path.clone(),
                    bytes: cache.bytes,
                    used_at: worktree
                        .children
                        .iter()
                        .map(|child| child.modified_at)
                        .fold(worktree.modified_at, Ord::max),
                    dependencies: cache
                        .rel_path
                        .rsplit('/')
                        .next()
                        .is_some_and(is_dependency_dir_name),
                });
            }
        }
        candidates
    }

    /// Worktrees of sleeping, stopped or absent agents first, then idle ones; the least
    /// recently used first, and in each its compiler output before its dependencies.
    /// Worktrees in use are left out.
    pub(super) async fn in_freeing_order(&self, candidates: Vec<Candidate>) -> Vec<Candidate> {
        let mut ranked = Vec::new();
        for candidate in candidates {
            if let Some((rank, _)) = self.worktree_users(&candidate).await {
                ranked.push((rank, candidate));
            }
        }
        ranked.sort_by(|(rank, a), (other_rank, b)| {
            (rank, a.used_at, &a.worktree, a.dependencies).cmp(&(
                other_rank,
                b.used_at,
                &b.worktree,
                b.dependencies,
            ))
        });
        ranked.into_iter().map(|(_, candidate)| candidate).collect()
    }

    /// The agents using the worktree and how readily it can be freed; `None` while one of them
    /// is in a turn or runs a server, or the state is unknown.
    pub(super) async fn worktree_users(&self, candidate: &Candidate) -> Option<(u8, Vec<AgentId>)> {
        let agents = self
            .deps
            .agents
            .list_by_project(candidate.project)
            .await
            .ok()?;
        let serving = lock(&self.build.serving)
            .as_ref()
            .and_then(Weak::upgrade)
            .map_or_else(HashSet::new, |serving| serving.serving_agents());
        let mut rank = 0;
        let mut users = Vec::new();
        for agent in agents.iter().filter(|agent| uses(agent, candidate)) {
            if is_busy_status(agent.status()) || serving.contains(&agent.id()) {
                return None;
            }
            if !matches!(
                agent.status(),
                AgentStatus::Asleep
                    | AgentStatus::Stopped
                    | AgentStatus::Failed { .. }
                    | AgentStatus::Created
            ) {
                rank = 1;
            }
            users.push(agent.id());
        }
        Some((rank, users))
    }
}

fn uses(agent: &Agent, candidate: &Candidate) -> bool {
    agent.workspace().is_some_and(|workspace| {
        workspace
            .checkouts()
            .iter()
            .chain(workspace.read_only_checkouts())
            .any(|checkout| checkout.path == candidate.worktree)
    })
}
