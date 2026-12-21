//! Applies provider `.env*` deny rules in a worktree at launch.

use super::AgentService;
use crate::ports::LaunchSpec;
use kas_domain::Agent;

impl AgentService {
    /// Writes the provider deny rule into a worktree. Failures are logged by the caller.
    pub(super) async fn apply_env_guard(&self, spec: &LaunchSpec, agent: &Agent) {
        if let Err(err) = self.try_apply_env_guard(&spec.cwd, agent).await {
            tracing::warn!(%err, "skipped env deny at launch");
        }
    }

    async fn try_apply_env_guard(
        &self,
        cwd: &std::path::Path,
        agent: &Agent,
    ) -> crate::AppResult<()> {
        let Some(style) = self.provider_info(agent).and_then(|info| info.env_deny) else {
            return Ok(());
        };
        if !self.is_agent_worktree(cwd, agent).await? {
            return Ok(());
        }
        self.deps.env_guard.apply(cwd, style).await.map(|_| ())
    }
}
