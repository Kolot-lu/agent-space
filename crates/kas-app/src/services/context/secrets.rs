//! Context-pack hint for using project secrets without reading `.env*` files.

use super::ContextService;
use crate::AppResult;
use kas_domain::{RoleName, Task};

/// One line shown when the task role may use a project secret.
pub(super) const SECRETS_LINE: &str = "Secrets: never read .env files. Use run_command(secrets=[…]) or \"$KAS_BIN\" exec --secrets NAME -- cmd. See list_secrets.";

impl ContextService {
    /// Secrets hint for `task`, or `None` when secrets are unbound or unused by the role.
    pub(super) async fn secrets_hint(&self, task: &Task) -> AppResult<Option<String>> {
        let Some(secrets) = self.secrets() else {
            return Ok(None);
        };
        let role = self.role_for_task(task).await?;
        if secrets.role_may_use_any(task.project_id(), &role).await? {
            Ok(Some(SECRETS_LINE.to_owned()))
        } else {
            Ok(None)
        }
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
