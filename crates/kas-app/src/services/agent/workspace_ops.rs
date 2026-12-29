//! Request, release and sync of an agent's project checkouts.

use super::AgentService;
use super::working_copy::working_copy_of;
use super::workspace_pick::{
    attach_checkout, released_checkouts, require_write, resolve_agent_repo, resolve_repo,
    sync_targets, workspace_after_release,
};
use crate::{AppError, AppResult, SyncOutcome};
use kas_domain::{Agent, AgentId, AgentWorkspace, IsolationMode, Project, ProjectId, Repo, RepoId};
use std::path::{Path, PathBuf};

/// Sync result for one repository checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoSyncOutcome {
    /// Repository that was synced.
    pub repo: RepoId,
    /// Display name of the repository.
    pub name: String,
    /// Sync outcome for that checkout.
    pub outcome: SyncOutcome,
}

/// Checkout released from an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleasedCheckout {
    /// Repository that was released.
    pub repo: RepoId,
    /// Display name of the repository.
    pub name: String,
    /// Worktree path left on disk.
    pub path: PathBuf,
}

impl AgentService {
    /// Creates or returns the agent's worktree of `repo` (the agent's primary repo when `None`).
    ///
    /// Idempotent when the agent already holds that repo. Another repo is added as an extra
    /// checkout. `branch` defaults to today's `kas/<zone>/<agent>` naming.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the agent, project or repo is missing,
    /// [`AppError::Validation`] when the volume is disk-paused, the project has no repo,
    /// or git refuses the branch, or runtime failures from worktree creation.
    pub async fn request_workspace(
        &self,
        agent: AgentId,
        repo: Option<RepoId>,
        branch: Option<String>,
    ) -> AppResult<PathBuf> {
        let entity = self.load_present_agent(agent).await?;
        let project = self.load_project(entity.project_id()).await?;
        let repo_entity = resolve_agent_repo(&project, &entity, repo)?;
        if let Some(path) = entity
            .workspace()
            .and_then(|workspace| workspace.checkout_of(repo_entity.id()))
        {
            return Ok(path.to_path_buf());
        }
        require_write(&entity, repo_entity)?;
        self.refuse_if_disk_paused(&project)?;
        let zone = self.zone_for(&project).await?;
        let path = self
            .create_requested_worktree(&zone, &entity, repo_entity, branch.as_deref())
            .await?;
        // Attached to the checkouts the agent has now: creating this one took a while.
        let (repo, checkout) = (repo_entity.id(), path.clone());
        self.update_agent(entity.id(), move |agent| {
            agent.set_workspace(attach_checkout(agent.workspace(), repo, checkout));
            Ok(())
        })
        .await?;
        self.schedule_storage_scan(project.id());
        Ok(path)
    }

    /// Detaches checkouts without deleting files.
    ///
    /// `repo` none releases every checkout. Releasing the cwd repo makes the next remaining
    /// checkout the cwd. With no checkout left the agent keeps a place without write access: its
    /// read-only snapshots, else an empty folder in the project's `.kas` zone. In a project that
    /// works in place it returns to the project root.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the agent, project or repo is missing, or storage failures.
    pub async fn release_workspace(
        &self,
        agent: AgentId,
        repo: Option<RepoId>,
    ) -> AppResult<Vec<ReleasedCheckout>> {
        let entity = self.load_present_agent(agent).await?;
        let Some(workspace) = entity.workspace().cloned() else {
            return Ok(Vec::new());
        };
        // A read-only agent holds nothing to release; moving it to the project folder would
        // give it more access than it has.
        if matches!(
            workspace,
            AgentWorkspace::InPlace { .. } | AgentWorkspace::ReadOnly { .. }
        ) {
            return Ok(Vec::new());
        }
        let project = self.load_project(entity.project_id()).await?;
        let released = released_checkouts(&project, &workspace, repo)?;
        let next = match workspace_after_release(&workspace, repo) {
            Some(next) => next,
            None => {
                self.workspace_without_checkouts(&project, &entity, &workspace)
                    .await?
            }
        };
        self.update_agent(entity.id(), move |agent| {
            agent.set_workspace(next);
            Ok(())
        })
        .await?;
        self.schedule_storage_scan(project.id());
        Ok(released)
    }

    /// Fast-forwards checkouts onto each repo's default branch without rewriting history.
    ///
    /// `repo` none syncs every checkout. Outcome is listed per repo.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the agent, project or repo is missing,
    /// [`AppError::Validation`] when the agent has no worktree, or runtime git failures.
    pub async fn sync_workspace(
        &self,
        agent: AgentId,
        repo: Option<RepoId>,
    ) -> AppResult<Vec<RepoSyncOutcome>> {
        let entity = self.load_present_agent(agent).await?;
        let Some(workspace) = entity.workspace() else {
            return Err(AppError::Validation("agent has no worktree to sync".into()));
        };
        if workspace.checkouts().is_empty() {
            return Err(AppError::Validation("agent has no worktree to sync".into()));
        }
        let project = self.load_project(entity.project_id()).await?;
        let targets = sync_targets(workspace, repo)?;
        let mut outcomes = Vec::with_capacity(targets.len());
        for checkout in targets {
            let repo_entity = resolve_repo(&project, Some(checkout.repo))?;
            let outcome = self
                .deps
                .workspace
                .sync_worktree(&checkout.path, repo_entity.default_branch())
                .await?;
            outcomes.push(RepoSyncOutcome {
                repo: checkout.repo,
                name: repo_entity.name().as_str().to_owned(),
                outcome,
            });
        }
        Ok(outcomes)
    }

    async fn workspace_without_checkouts(
        &self,
        project: &Project,
        agent: &Agent,
        released: &AgentWorkspace,
    ) -> AppResult<AgentWorkspace> {
        if project.isolation() == IsolationMode::InPlace {
            self.remove_snapshots(project, released).await;
            return Ok(AgentWorkspace::InPlace {
                cwd: project.root().to_path_buf(),
            });
        }
        let read_only = released.read_only_checkouts().to_vec();
        let cwd = match read_only.first() {
            Some(snapshot) => snapshot.path.clone(),
            None => self.idle_folder(project, agent).await?,
        };
        Ok(AgentWorkspace::ReadOnly { cwd, read_only })
    }

    /// Empty `<zone>/idle/<agent>` folder for an agent that holds no repository.
    async fn idle_folder(&self, project: &Project, agent: &Agent) -> AppResult<PathBuf> {
        let zone = self.zone_for(project).await?;
        let folder = zone.join("idle").join(agent.name().as_str());
        tokio::fs::create_dir_all(&folder)
            .await
            .map_err(|err| AppError::Runtime(format!("create {}: {err}", folder.display())))?;
        Ok(folder)
    }

    /// Removes the agent's read-only snapshots. A snapshot with local changes stays on disk.
    async fn remove_snapshots(&self, project: &Project, workspace: &AgentWorkspace) {
        let Ok(zone) = self.zone_for(project).await else {
            return;
        };
        for snapshot in workspace.read_only_checkouts() {
            if let Err(err) = self
                .deps
                .workspace
                .remove_worktree(&zone, &snapshot.path)
                .await
            {
                tracing::warn!(%err, path = %snapshot.path.display(), "could not remove read-only snapshot");
            }
        }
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
                    .create_worktree(zone, &working_copy_of(agent), repo.path())
                    .await
            }
            Some(name) => {
                self.deps
                    .workspace
                    .create_worktree_on(
                        zone,
                        &working_copy_of(agent),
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
