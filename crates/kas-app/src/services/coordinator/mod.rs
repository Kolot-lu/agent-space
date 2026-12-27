//! Starts, resumes and relays user text to one project's coordinator agent.

mod ensure;
mod prompts;
mod send;

use crate::ports::{PromptDelivery, WorktreeRemoval};
use crate::services::{AgentService, MailboxService, SettingsService};
use crate::{AppError, AppEvent, AppResult, Deps};
use kas_domain::{Agent, AgentWorkspace, PermissionMode, ProjectId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::Mutex as AsyncMutex;

/// Starts, resumes and relays user text to one project's coordinator agent.
pub struct CoordinatorService {
    deps: Deps,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    settings: Arc<SettingsService>,
    secrets: Mutex<Option<Arc<crate::services::SecretsService>>>,
    onboarding: Mutex<Option<Arc<crate::services::OnboardingService>>>,
    /// Per-project async locks so two concurrent [`Self::ensure_started`] calls for the same
    /// project never both spawn a coordinator.
    locks: Mutex<HashMap<ProjectId, Arc<AsyncMutex<()>>>>,
}

impl CoordinatorService {
    /// Builds a service over the shared agent/mailbox/settings services.
    #[must_use]
    pub fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        settings: Arc<SettingsService>,
    ) -> Self {
        Self {
            deps,
            agents,
            mailbox,
            settings,
            secrets: Mutex::new(None),
            onboarding: Mutex::new(None),
            locks: Mutex::new(HashMap::new()),
        }
    }

    /// Binds the secrets service used to delete vault values when a project is removed.
    pub fn bind_secrets(&self, secrets: Arc<crate::services::SecretsService>) {
        *crate::services::lock(&self.secrets) = Some(secrets);
    }

    /// Binds onboarding so a newly spawned coordinator gets the note of the latest run
    /// (a run after project creation finishes before any coordinator exists).
    pub fn bind_onboarding(&self, onboarding: Arc<crate::services::OnboardingService>) {
        *crate::services::lock(&self.onboarding) = Some(onboarding);
    }

    /// Ensures a live coordinator exists for `project`: returns it if already live, resumes it
    /// if `Stopped` with a session, or spawns a fresh one (sending the bootstrap prompt) if
    /// none exists yet.
    ///
    /// `initial_mode` is used only when spawning a new coordinator; an existing one keeps its mode.
    ///
    /// Safe against two concurrent calls for the same project: only one coordinator is created.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the resolved provider cannot run MCP,
    /// [`AppError::Runtime`] when an existing coordinator is unrecoverable (stopped/failed with
    /// no resumable session), or any underlying spawn/restart failure.
    pub async fn ensure_started(
        &self,
        project: ProjectId,
        initial_mode: PermissionMode,
    ) -> AppResult<Agent> {
        let project_lock = self.lock_for(project);
        let _guard = project_lock.lock().await;
        Ok(self
            .ensure_started_locked(project, initial_mode, None)
            .await?
            .agent())
    }

    /// Ensures a coordinator is running, then delivers `text` to it: as a prompt now if it is
    /// idle, into its running turn when the provider can steer, or queued until the turn ends.
    /// Other statuses (paused, waiting for a limit) keep it as a mailbox message.
    ///
    /// When no coordinator exists yet, spawns one and puts `text` in the same first prompt as
    /// the bootstrap (no mailbox note).
    ///
    /// `initial_mode` is passed as `initial_mode.unwrap_or(PermissionMode::Manual)` when this
    /// message starts a new coordinator.
    ///
    /// # Errors
    /// Returns whatever [`Self::ensure_started`] or the delivery path returns.
    pub async fn send(
        &self,
        project: ProjectId,
        text: String,
        initial_mode: Option<PermissionMode>,
    ) -> AppResult<PromptDelivery> {
        let mode = initial_mode.unwrap_or(PermissionMode::Manual);
        let project_lock = self.lock_for(project);
        let _guard = project_lock.lock().await;
        let outcome = self
            .ensure_started_locked(project, mode, Some(text.clone()))
            .await?;
        if outcome.included_first_message() {
            // UserMessage was recorded in `spawn_new` right after spawn.
            return Ok(PromptDelivery::Sent);
        }
        self.route_to_live(outcome.agent(), text).await
    }

    /// Removes a project from Kolot Agent Space without touching the project's own files.
    ///
    /// Holds the per-project coordinator lock for the whole operation so no coordinator can be
    /// spawned while removal runs. Stops live agents, safely removes their worktrees (never
    /// `--force`; dirty trees are kept), deletes stored project data, then publishes
    /// [`AppEvent::ProjectDeleted`].
    ///
    /// Lives here (not on [`crate::ProjectService`]) because removal needs both the lock and
    /// [`AgentService`].
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the project is missing, or stop/workspace/storage
    /// failures.
    pub async fn remove_project(&self, id: ProjectId) -> AppResult<()> {
        let project_lock = self.lock_for(id);
        let _guard = project_lock.lock().await;
        let project = self
            .deps
            .projects
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "project",
                id: id.to_string(),
            })?;
        let zone = match self.agents.storage() {
            Some(storage) => storage.zone_root(&project).await?,
            None => crate::resolve_zone(&project),
        };
        // Removed agents too: their checkouts are still on disk.
        let agents = self.deps.agents.list_all_by_project(id).await?;
        for agent in &agents {
            if !agent.is_removed() && !agent.status().is_terminal() {
                self.agents
                    .stop(crate::ProjectScope::Project(id), agent.id())
                    .await?;
            }
        }
        for agent in &agents {
            if let Some(folder) = agent.workspace().and_then(AgentWorkspace::idle_folder) {
                let _kept = tokio::fs::remove_dir(folder).await;
            }
            // A read-only agent's cwd may be a plain folder, so only its snapshots are worktrees.
            let cwd = match agent.workspace() {
                Some(AgentWorkspace::Worktree { cwd, .. }) => cwd,
                Some(AgentWorkspace::ReadOnly { read_only, .. }) => match read_only.first() {
                    Some(snapshot) => &snapshot.path,
                    None => continue,
                },
                _ => continue,
            };
            match self.deps.workspace.remove_worktree(&zone, cwd).await {
                Ok(WorktreeRemoval::Removed) => {}
                Ok(WorktreeRemoval::KeptWithChanges) => {
                    tracing::warn!(
                        path = %cwd.display(),
                        "kept dirty agent worktree during project removal"
                    );
                }
                Err(err) => {
                    tracing::warn!(
                        path = %cwd.display(),
                        %err,
                        "kept agent worktree after removal failure"
                    );
                }
            }
        }
        // Assets and undo before the project row so a mid-failure retry can finish.
        self.deps.project_assets.remove_project_assets(id).await?;
        self.deps.identity_undo.clear(id).await?;
        let secrets = crate::services::lock(&self.secrets).clone();
        if let Some(secrets) = secrets {
            secrets.delete_project_secrets(id).await?;
        }
        self.deps.projects.delete_data(id).await?;
        self.drop_lock_entry(id);
        self.deps.bus.publish(AppEvent::ProjectDeleted { id });
        Ok(())
    }

    fn lock_for(&self, project: ProjectId) -> Arc<AsyncMutex<()>> {
        let mut map = crate::services::lock(&self.locks);
        Arc::clone(
            map.entry(project)
                .or_insert_with(|| Arc::new(AsyncMutex::new(()))),
        )
    }

    /// Drops the per-project lock entry after a successful removal (caller still holds the guard).
    fn drop_lock_entry(&self, project: ProjectId) {
        crate::services::lock(&self.locks).remove(&project);
    }
}
