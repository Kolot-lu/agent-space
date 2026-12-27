//! Ensure a live coordinator exists under the per-project lock.

use super::CoordinatorService;
use crate::{AppError, AppResult};
use kas_domain::{Agent, AgentKind, AgentStatus, PermissionMode, ProjectId};

impl CoordinatorService {
    /// Shared body of [`Self::ensure_started`] / [`Self::send`] (caller holds the project lock).
    ///
    /// When `first_message` is `Some` and a new coordinator is spawned, that text is appended to
    /// the bootstrap prompt and must not also be mailbox-routed by the caller.
    pub(super) async fn ensure_started_locked(
        &self,
        project: ProjectId,
        initial_mode: PermissionMode,
        first_message: Option<String>,
    ) -> AppResult<EnsureOutcome> {
        let existing = self.find_coordinator(project).await?;
        match existing {
            Some(agent) if !agent.status().is_terminal() => Ok(EnsureOutcome::Existing(agent)),
            // A failed coordinator (its provider process died) resumes its recorded session
            // like a stopped one; otherwise the project's chat stays blocked for good.
            Some(agent)
                if matches!(
                    agent.status(),
                    AgentStatus::Stopped | AgentStatus::Failed { .. }
                ) && agent.session_id().is_some() =>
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
}

/// Result of ensuring a coordinator exists (under the project lock).
pub(super) enum EnsureOutcome {
    Existing(Agent),
    SpawnedWithMessage {
        agent: Agent,
        included_first_message: bool,
    },
}

impl EnsureOutcome {
    pub(super) fn agent(self) -> Agent {
        match self {
            Self::Existing(agent) | Self::SpawnedWithMessage { agent, .. } => agent,
        }
    }

    pub(super) fn included_first_message(&self) -> bool {
        matches!(
            self,
            Self::SpawnedWithMessage {
                included_first_message: true,
                ..
            }
        )
    }
}
