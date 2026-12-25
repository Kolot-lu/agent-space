//! Fills the user's protected checkouts and writes worktree `.env*` deny files at launch.

use super::AgentService;
use crate::AppResult;
use crate::ports::LaunchSpec;
use kas_domain::Agent;
use std::path::PathBuf;

impl AgentService {
    /// Sets [`LaunchSpec::protected_env_roots`]: the project root and every repo checkout.
    pub(super) async fn fill_protected_env_roots(
        &self,
        spec: &mut LaunchSpec,
        agent: &Agent,
    ) -> AppResult<()> {
        let project = self.load_project(agent.project_id()).await?;
        let mut roots: Vec<PathBuf> = vec![project.root().to_path_buf()];
        for repo in project.repos() {
            if !roots.iter().any(|root| root == repo.path()) {
                roots.push(repo.path().to_path_buf());
            }
        }
        spec.protected_env_roots = roots;
        Ok(())
    }

    /// Writes the provider deny file into a worktree. Failures are logged, not returned.
    pub(super) async fn apply_env_guard(&self, spec: &LaunchSpec, agent: &Agent) {
        if let Err(err) = self.try_apply_env_guard(spec, agent).await {
            tracing::warn!(%err, "skipped env deny at launch");
        }
    }

    async fn try_apply_env_guard(&self, spec: &LaunchSpec, agent: &Agent) -> AppResult<()> {
        let Some(style) = self.provider_info(agent).and_then(|info| info.env_deny) else {
            return Ok(());
        };
        if !style.writes_worktree_file() || !self.is_agent_worktree(&spec.cwd, agent).await? {
            return Ok(());
        }
        self.deps
            .env_guard
            .apply(&spec.cwd, style, &spec.protected_env_roots)
            .await
            .map(|_| ())
    }
}
