//! Context-pack hint for using project secrets without reading `.env*` files.

use super::ContextService;
use crate::AppResult;
use kas_domain::{RoleName, Task};

/// Shown in every pack: the user's `.env*` files hold real keys and are off limits.
pub(super) const ENV_LINE: &str = "Never read, cat, grep or print .env* files in the user's repositories: they hold the user's real keys. To run a backend, use the secrets below or create a .env in your own worktree from .env.example with local values.";

/// Shown when the task role may use a project secret.
pub(super) const SECRETS_LINE: &str = "Secrets for local work: run_command(secrets=[…]) or \"$KAS_BIN\" exec --secrets NAME -- cmd. See list_secrets.";

impl ContextService {
    /// The `.env` rule, plus the secrets line when the task role may use a project secret.
    pub(super) async fn secrets_hints(&self, task: &Task) -> AppResult<Vec<String>> {
        let mut lines = vec![ENV_LINE.to_owned()];
        if let Some(secrets) = self.secrets() {
            let role = self.role_for_task(task).await?;
            if secrets.role_may_use_any(task.project_id(), &role).await? {
                lines.push(SECRETS_LINE.to_owned());
            }
        }
        Ok(lines)
    }

    async fn role_for_task(&self, task: &Task) -> AppResult<RoleName> {
        let Some(agent_id) = task.assignee() else {
            return Ok(task.role().clone());
        };
        match self.deps.agents.get(agent_id).await? {
            Some(agent) => Ok(agent.role().clone()),
            None => Ok(task.role().clone()),
        }
    }
}
