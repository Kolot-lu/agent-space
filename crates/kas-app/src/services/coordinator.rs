//! Starts, resumes and relays user text to one project's coordinator agent.

use crate::ports::WorktreeRemoval;
use crate::services::{AgentService, MailboxService, SettingsService};
use crate::{AppError, AppEvent, AppResult, Deps};
use kas_domain::{
    Agent, AgentKind, AgentName, AgentStatus, AgentWorkspace, MessageKind, PermissionMode, Project,
    ProjectId, Recipient, RoleName, Sender,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::Mutex as AsyncMutex;

/// Starts, resumes and relays user text to one project's coordinator agent.
pub struct CoordinatorService {
    deps: Deps,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    settings: Arc<SettingsService>,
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
            locks: Mutex::new(HashMap::new()),
        }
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
    /// idle, or as a mailbox message (delivered once its current turn ends) if it is busy.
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
    ) -> AppResult<()> {
        let mode = initial_mode.unwrap_or(PermissionMode::Manual);
        let project_lock = self.lock_for(project);
        let _guard = project_lock.lock().await;
        let outcome = self
            .ensure_started_locked(project, mode, Some(text.clone()))
            .await?;
        if outcome.included_first_message() {
            // UserMessage was recorded in `spawn_new` right after spawn.
            return Ok(());
        }
        let agent = outcome.agent();
        self.agents.record_user_message(agent.id(), &text).await?;
        self.route_to_live(agent, text).await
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
        self.deps
            .projects
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "project",
                id: id.to_string(),
            })?;
        let agents = self.deps.agents.list_by_project(id).await?;
        for agent in &agents {
            if !agent.status().is_terminal() {
                self.agents.stop(agent.id()).await?;
            }
        }
        for agent in &agents {
            let Some(AgentWorkspace::Worktree { cwd, .. }) = agent.workspace() else {
                continue;
            };
            match self.deps.workspace.remove_worktree(cwd).await {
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
        self.deps.projects.delete_data(id).await?;
        self.drop_lock_entry(id);
        self.deps.bus.publish(AppEvent::ProjectDeleted { id });
        Ok(())
    }

    /// Shared body of [`Self::ensure_started`] / [`Self::send`] (caller holds the project lock).
    ///
    /// When `first_message` is `Some` and a new coordinator is spawned, that text is appended to
    /// the bootstrap prompt and must not also be mailbox-routed by the caller.
    async fn ensure_started_locked(
        &self,
        project: ProjectId,
        initial_mode: PermissionMode,
        first_message: Option<String>,
    ) -> AppResult<EnsureOutcome> {
        let existing = self.find_coordinator(project).await?;
        match existing {
            Some(agent) if !agent.status().is_terminal() => Ok(EnsureOutcome::Existing(agent)),
            Some(agent)
                if matches!(agent.status(), AgentStatus::Stopped)
                    && agent.session_id().is_some() =>
            {
                Ok(EnsureOutcome::Existing(
                    self.agents.restart(agent.id()).await?,
                ))
            }
            Some(agent) => Err(AppError::Runtime(format!(
                "project `{project}` coordinator `{}` is `{}` with no session to resume",
                agent.id(),
                agent.status().name()
            ))),
            None => {
                let agent = self
                    .spawn_new(project, initial_mode, first_message.as_deref())
                    .await?;
                Ok(EnsureOutcome::SpawnedWithMessage {
                    agent,
                    included_first_message: first_message.is_some(),
                })
            }
        }
    }

    async fn find_coordinator(&self, project: ProjectId) -> AppResult<Option<Agent>> {
        Ok(self
            .deps
            .agents
            .list_by_project(project)
            .await?
            .into_iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator))
    }

    async fn route_to_live(&self, agent: Agent, text: String) -> AppResult<()> {
        if matches!(agent.status(), AgentStatus::Idle) {
            match self.agents.send_input(agent.id(), text.clone()).await {
                Ok(()) => return Ok(()),
                // Lost the race: the agent stopped being idle between our check above and the
                // provider actually accepting the prompt. Fall through to the mailbox instead
                // of losing the text.
                Err(err) if is_turn_in_flight(&err) => {}
                Err(err) => return Err(err),
            }
        }
        self.mailbox
            .send(
                agent.project_id(),
                Sender::User,
                Recipient::Agent { id: agent.id() },
                MessageKind::Note,
                "message from the user".to_owned(),
                text,
                None,
            )
            .await
            .map(|_| ())
    }

    async fn spawn_new(
        &self,
        project: ProjectId,
        initial_mode: PermissionMode,
        first_message: Option<&str>,
    ) -> AppResult<Agent> {
        let project_entity =
            self.deps
                .projects
                .get(project)
                .await?
                .ok_or_else(|| AppError::NotFound {
                    entity: "project",
                    id: project.to_string(),
                })?;
        let role = RoleName::new("coordinator")?;
        let name = AgentName::new("coordinator")?;
        let model = self.settings.resolve(true, project, &role, None);
        if !self.deps.connector.supports_mcp(&model.provider) {
            return Err(AppError::Validation(format!(
                "provider `{}` cannot run the coordinator: no MCP support",
                model.provider
            )));
        }
        let agent = self
            .agents
            .spawn(
                project,
                name,
                role,
                AgentKind::Coordinator,
                model,
                initial_mode,
            )
            .await?;
        if let Some(message) = first_message {
            self.agents.record_user_message(agent.id(), message).await?;
        }
        let prompt = first_prompt(&project_entity, first_message);
        self.agents.send_input(agent.id(), prompt).await?;
        self.agents.get(agent.id()).await
    }

    fn lock_for(&self, project: ProjectId) -> Arc<AsyncMutex<()>> {
        let mut map = self
            .locks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(
            map.entry(project)
                .or_insert_with(|| Arc::new(AsyncMutex::new(()))),
        )
    }

    /// Drops the per-project lock entry after a successful removal (caller still holds the guard).
    fn drop_lock_entry(&self, project: ProjectId) {
        self.locks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&project);
    }
}

/// Result of ensuring a coordinator exists (under the project lock).
enum EnsureOutcome {
    Existing(Agent),
    SpawnedWithMessage {
        agent: Agent,
        included_first_message: bool,
    },
}

impl EnsureOutcome {
    fn agent(self) -> Agent {
        match self {
            Self::Existing(agent) | Self::SpawnedWithMessage { agent, .. } => agent,
        }
    }

    fn included_first_message(&self) -> bool {
        matches!(
            self,
            Self::SpawnedWithMessage {
                included_first_message: true,
                ..
            }
        )
    }
}

/// True for the one error [`crate::ports::AgentSession::prompt`] returns when a turn is
/// already running on the session (see `kas-providers::acp::session`): the specific race
/// [`CoordinatorService::send`] falls back to the mailbox for.
fn is_turn_in_flight(err: &AppError) -> bool {
    matches!(err, AppError::Busy(_))
}

/// Bootstrap prompt: the coordinator system prompt plus a short project header.
fn bootstrap_prompt(project: &Project) -> String {
    let isolation_line = match project.isolation() {
        kas_domain::IsolationMode::InPlace => {
            "Agents share one folder: give each agent its own files or area, never two agents the same file."
        }
        kas_domain::IsolationMode::Worktrees => {
            "Each agent works in its own git worktree and branch."
        }
    };
    format!(
        "{}\n\nProject: {} ({})\n{isolation_line}",
        crate::prompts::COORDINATOR,
        project.name().as_str(),
        project.id()
    )
}

/// First prompt for a newly spawned coordinator, optionally including the user's first message.
fn first_prompt(project: &Project, first_message: Option<&str>) -> String {
    let bootstrap = bootstrap_prompt(project);
    match first_message {
        Some(text) => format!("{bootstrap}\n\n---\n\nThe user's first message:\n{text}"),
        None => bootstrap,
    }
}

#[cfg(test)]
mod bootstrap_tests {
    #![allow(clippy::expect_used)]

    use super::{bootstrap_prompt, first_prompt};
    use kas_domain::test_support::abs_path;
    use kas_domain::{IsolationMode, Project, ProjectId, ProjectName};
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn project_with(mode: IsolationMode) -> Project {
        let mut project = Project::new(
            ProjectId::from_uuid(Uuid::from_u128(1)),
            ProjectName::new("Demo").expect("name"),
            OffsetDateTime::UNIX_EPOCH,
        );
        project.set_root(abs_path("demo")).expect("root");
        project.set_isolation(mode);
        project
    }

    #[test]
    fn bootstrap_prompt_mentions_in_place_isolation() {
        let prompt = bootstrap_prompt(&project_with(IsolationMode::InPlace));
        assert!(prompt.contains(
            "Agents share one folder: give each agent its own files or area, never two agents the same file."
        ));
    }

    #[test]
    fn bootstrap_prompt_mentions_worktrees_isolation() {
        let prompt = bootstrap_prompt(&project_with(IsolationMode::Worktrees));
        assert!(prompt.contains("Each agent works in its own git worktree and branch."));
    }

    #[test]
    fn first_prompt_appends_user_message() {
        let prompt = first_prompt(
            &project_with(IsolationMode::InPlace),
            Some("set up the repo"),
        );
        assert!(prompt.contains("The user's first message:\nset up the repo"));
        assert!(prompt.contains("---"));
    }
}
