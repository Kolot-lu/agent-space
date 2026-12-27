//! Repositories a task pack should read: named task paths, else the assignee worktree.

use super::ContextService;
use crate::AppResult;
use kas_domain::{AgentWorkspace, Project, RepoId, Task, parse_repo_path};

/// Repositories that limit the pack's code-map slice and search.
pub(super) struct TaskRepos {
    ids: Vec<RepoId>,
}

impl TaskRepos {
    /// One repo when the task names a single repo or the assignee holds one worktree.
    pub(super) fn only(&self) -> Option<RepoId> {
        match self.ids.as_slice() {
            [repo] => Some(*repo),
            _ => None,
        }
    }
}

impl ContextService {
    /// Repos named in task paths, else the assignee's worktree repo, else every repo.
    pub(super) async fn task_repos(&self, task: &Task) -> AppResult<(Project, TaskRepos)> {
        let project = crate::services::lookup::load_project(&self.deps, task.project_id()).await?;
        let named = named_repos(&project, task);
        if !named.is_empty() {
            return Ok((project, TaskRepos { ids: named }));
        }
        if let Some(repo) = self.assignee_repo(task).await? {
            return Ok((project, TaskRepos { ids: vec![repo] }));
        }
        Ok((project, TaskRepos { ids: Vec::new() }))
    }

    async fn assignee_repo(&self, task: &Task) -> AppResult<Option<RepoId>> {
        let Some(assignee) = task.assignee() else {
            return Ok(None);
        };
        let Some(agent) = self.deps.agents.get(assignee).await? else {
            return Ok(None);
        };
        Ok(match agent.workspace() {
            Some(AgentWorkspace::Worktree { repo, .. }) => Some(*repo),
            Some(AgentWorkspace::ReadOnly { read_only, .. }) => {
                read_only.first().map(|item| item.repo)
            }
            _ => None,
        })
    }
}

fn named_repos(project: &Project, task: &Task) -> Vec<RepoId> {
    let mut ids = Vec::new();
    for file in &task.spec().files {
        let Ok(parsed) = parse_repo_path(project, file) else {
            continue;
        };
        let named = file
            .split_once(':')
            .is_some_and(|(prefix, _)| project.repo_by_name(prefix).is_some());
        if named && !ids.contains(&parsed.repo) {
            ids.push(parsed.repo);
        }
    }
    ids
}

/// Relative folder of a task file after stripping a `name:` prefix.
pub(super) fn task_folder(project: &Project, file: &str) -> String {
    parse_repo_path(project, file).map_or_else(|_| file.to_owned(), |parsed| parsed.path)
}
