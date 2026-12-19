//! Request, release and sync of an agent's project checkout.

use super::AgentService;
use crate::{AppError, AppResult, SyncOutcome};
use kas_domain::{Agent, AgentId, AgentWorkspace, Project, ProjectId, Repo, RepoId};
use std::path::{Path, PathBuf};

impl AgentService {
    /// Creates or returns the agent's worktree of `repo` (primary repo when `None`).
    ///
    /// Idempotent when the agent already has a worktree of that repo. `branch` defaults to
    /// today's `kas/<zone>/<agent>` naming; a given branch is checked out or created from the
    /// repo default branch. The live session is not restarted.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the agent, project or repo is missing,
    /// [`AppError::Validation`] when the agent already holds another repo, the volume is
    /// disk-paused, the project has no repo, or git refuses the branch,
    /// or runtime failures from worktree creation.
    pub async fn request_workspace(
        &self,
        agent: AgentId,
        repo: Option<RepoId>,
        branch: Option<String>,
    ) -> AppResult<PathBuf> {
        let mut entity = self.load_agent(agent).await?;
        let project = self.load_project(entity.project_id()).await?;
        let repo_entity = resolve_repo(&project, repo)?;
        if let Some(path) = existing_worktree(&entity, repo_entity.id()) {
            return path;
        }
        self.refuse_if_disk_paused(&project)?;
        let zone = self.zone_for(&project).await?;
        let cwd = self
            .create_requested_worktree(&zone, &entity, repo_entity, branch.as_deref())
            .await?;
        entity.set_workspace(AgentWorkspace::Worktree {
            cwd: cwd.clone(),
            repo: repo_entity.id(),
        });
        self.save_agent(entity).await?;
        self.schedule_storage_scan(project.id());
        Ok(cwd)
    }

    /// Detaches the agent's worktree without deleting files; in-place agents are unchanged.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the agent or project is missing, or storage failures.
    pub async fn release_workspace(&self, agent: AgentId) -> AppResult<()> {
        let mut entity = self.load_agent(agent).await?;
        if !matches!(entity.workspace(), Some(AgentWorkspace::Worktree { .. })) {
            return Ok(());
        }
        let project = self.load_project(entity.project_id()).await?;
        entity.set_workspace(AgentWorkspace::InPlace {
            cwd: project.root().to_path_buf(),
        });
        self.save_agent(entity).await?;
        self.schedule_storage_scan(project.id());
        Ok(())
    }

    /// Fast-forwards the agent's worktree onto the repo default branch without rewriting history.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the agent, project or repo is missing,
    /// [`AppError::Validation`] when the agent has no worktree, or runtime git failures.
    pub async fn sync_workspace(&self, agent: AgentId) -> AppResult<SyncOutcome> {
        let entity = self.load_agent(agent).await?;
        let Some(AgentWorkspace::Worktree { cwd, repo }) = entity.workspace() else {
            return Err(AppError::Validation("agent has no worktree to sync".into()));
        };
        let project = self.load_project(entity.project_id()).await?;
        let repo_entity = resolve_repo(&project, Some(*repo))?;
        self.deps
            .workspace
            .sync_worktree(cwd, repo_entity.default_branch())
            .await
    }

    async fn create_requested_worktree(
        &self,
        zone: &Path,
        agent: &Agent,
        repo: &Repo,
        branch: Option<&str>,
    ) -> AppResult<PathBuf> {
        match branch {
            None => {
                self.deps
                    .workspace
                    .create_worktree(zone, agent.name(), repo.path())
                    .await
            }
            Some(name) => {
                self.deps
                    .workspace
                    .create_worktree_on(
                        zone,
                        agent.name(),
                        repo.path(),
                        name,
                        repo.default_branch(),
                    )
                    .await
            }
        }
    }

    fn schedule_storage_scan(&self, project: ProjectId) {
        if let Some(storage) = self.storage() {
            storage.schedule_scan(project);
        }
    }
}

fn resolve_repo(project: &Project, repo: Option<RepoId>) -> AppResult<&Repo> {
    match repo {
        Some(id) => project
            .repos()
            .iter()
            .find(|item| item.id() == id)
            .ok_or_else(|| AppError::NotFound {
                entity: "repo",
                id: id.to_string(),
            }),
        None => project.repos().first().ok_or_else(|| {
            AppError::Validation("project has no repository for a workspace".into())
        }),
    }
}

fn existing_worktree(agent: &Agent, repo: RepoId) -> Option<AppResult<PathBuf>> {
    match agent.workspace() {
        Some(AgentWorkspace::Worktree { cwd, repo: held }) if *held == repo => {
            Some(Ok(cwd.clone()))
        }
        Some(AgentWorkspace::Worktree { .. }) => Some(Err(AppError::Validation(
            "release the current workspace first".into(),
        ))),
        _ => None,
    }
}
