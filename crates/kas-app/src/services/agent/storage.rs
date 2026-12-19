//! Zone resolution and temp redirection for agent processes.

use super::AgentService;
use crate::AppResult;
use crate::ports::LaunchSpec;
use kas_domain::{Agent, Project};

impl AgentService {
    pub(super) async fn zone_for(&self, project: &Project) -> AppResult<std::path::PathBuf> {
        if let Some(storage) = self.storage() {
            return storage.zone_root(project).await;
        }
        let zone = crate::services::storage::resolve_zone(project);
        crate::services::storage::ensure_zone(&zone).await?;
        Ok(zone)
    }

    pub(super) async fn redirect_temp(
        &self,
        spec: &mut LaunchSpec,
        agent: &Agent,
    ) -> AppResult<()> {
        let Some(storage) = self.storage() else {
            return Ok(());
        };
        let project = self.load_project(agent.project_id()).await?;
        let tmp = storage.ensure_tmp(&project, agent.name().as_str()).await?;
        let value = tmp.to_string_lossy().into_owned();
        spec.extra_env.insert("TMPDIR", value.clone());
        spec.extra_env.insert("TEMP", value.clone());
        spec.extra_env.insert("TMP", value);
        Ok(())
    }
}
