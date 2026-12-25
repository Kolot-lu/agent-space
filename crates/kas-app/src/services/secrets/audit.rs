//! Audit trail of secret use: listing, recording and the task attribution.

use super::SecretRequest;
use super::SecretsService;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    Agent, AgentId, ProjectId, Secret, SecretId, SecretUse, SecretUseId, SecretUseOutcome, TaskId,
    TaskStatus,
};

const COMMAND_MAX_CHARS: usize = 300;

impl SecretsService {
    /// Newest injection rows of the scoped project.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn list_uses(&self, scope: ProjectScope, limit: usize) -> AppResult<Vec<SecretUse>> {
        self.list_uses_filtered(scope, limit, None, None).await
    }

    /// Newest audit rows of the scoped project, optionally filtered.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn list_uses_filtered(
        &self,
        scope: ProjectScope,
        limit: usize,
        secret: Option<SecretId>,
        agent: Option<AgentId>,
    ) -> AppResult<Vec<SecretUse>> {
        let ProjectScope::Project(project) = scope else {
            return Err(AppError::Validation(
                "list_uses needs a project scope".into(),
            ));
        };
        self.require_project(project).await?;
        let mut items = self.secrets().list_uses(project, 10_000).await?;
        items.retain(|used| {
            secret.is_none_or(|want| used.secret() == want)
                && agent.is_none_or(|want| used.agent() == Some(want))
        });
        items.truncate(limit);
        Ok(items)
    }

    /// Records a denied grant for the audit log.
    ///
    /// # Errors
    /// Missing secret or storage failures.
    pub async fn record_denied(
        &self,
        project: ProjectId,
        secret: SecretId,
        agent: Option<AgentId>,
    ) -> AppResult<()> {
        let loaded = self.require_project_secret(project, secret).await?;
        let request = SecretRequest {
            project,
            agent,
            names: vec![loaded.name().clone()],
            env: Some(loaded.env().clone()),
            repo: None,
            cwd: None,
            command: None,
        };
        let task = match agent {
            Some(id) => {
                let caller = self.load_request_agent(Some(id)).await?;
                match caller.as_ref() {
                    Some(item) => agent_task(self, item).await,
                    None => None,
                }
            }
            None => None,
        };
        self.audit_rows(&request, &[loaded], SecretUseOutcome::Denied, task)
            .await
    }

    pub(super) async fn audit_ready(
        &self,
        request: &SecretRequest,
        matched: &[Secret],
        agent: Option<&Agent>,
    ) -> AppResult<()> {
        let task = match agent {
            Some(item) => agent_task(self, item).await,
            None => None,
        };
        self.audit_rows(request, matched, SecretUseOutcome::Injected, task)
            .await
    }

    pub(super) async fn audit_rows(
        &self,
        request: &SecretRequest,
        matched: &[Secret],
        outcome: SecretUseOutcome,
        task: Option<TaskId>,
    ) -> AppResult<()> {
        let command = request.command.as_deref().map(truncate_command);
        let now = self.deps.clock.now();
        for secret in matched {
            let used = SecretUse::new(
                SecretUseId::from_uuid(self.deps.ids.next_uuid()),
                secret.id(),
                request.project,
                request.agent,
                command.clone(),
                now,
            )
            .map_err(AppError::from)?
            .with_context(task, outcome);
            self.secrets().record_use(&used).await?;
            self.deps.bus.publish(crate::AppEvent::SecretUsed {
                project: request.project,
                secret: secret.id(),
            });
        }
        Ok(())
    }
}

pub(super) async fn agent_task(service: &SecretsService, agent: &Agent) -> Option<TaskId> {
    let tasks = service
        .deps
        .tasks
        .list_by_project(agent.project_id())
        .await
        .ok()?;
    tasks.into_iter().find_map(|task| {
        if task.assignee() != Some(agent.id()) {
            return None;
        }
        matches!(task.status(), TaskStatus::InProgress | TaskStatus::Review).then_some(task.id())
    })
}

fn truncate_command(command: &str) -> String {
    command.chars().take(COMMAND_MAX_CHARS).collect()
}
