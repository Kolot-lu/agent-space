//! Fills launch MCP servers and materializes skills before the connector starts.

use super::AgentService;
use crate::ports::LaunchSpec;
use crate::services::tooling::LaunchSkillRef;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Agent, AgentId, AgentKind, SkillName, TaskStatus};
use std::path::{Component, Path, PathBuf};

impl AgentService {
    pub(super) async fn fill_extra_mcp(
        &self,
        spec: &mut LaunchSpec,
        agent: &Agent,
    ) -> AppResult<()> {
        let Some(tooling) = self.tooling() else {
            return Ok(());
        };
        let loaded = tooling
            .servers_for_launch(
                ProjectScope::Project(agent.project_id()),
                agent.project_id(),
                agent.role(),
            )
            .await?;
        if !loaded.skipped.is_empty() {
            let names: Vec<&str> = loaded
                .skipped
                .iter()
                .map(|(name, _)| name.as_str())
                .collect();
            tracing::warn!(servers = ?names, "skipped MCP servers at launch");
        }
        spec.extra_mcp = loaded.servers;
        Ok(())
    }

    /// Copies chosen skills into the worktree, or skips when the provider has no folder.
    pub(super) async fn deliver_launch_skills(&self, spec: &LaunchSpec, agent: &Agent) {
        self.apply_env_guard(spec, agent).await;
        if let Err(err) = self.try_deliver_launch_skills(&spec.cwd, agent).await {
            tracing::warn!(%err, "skipped skill materialize at launch");
        }
    }

    /// Re-copies launch skills after a task is assigned or started. Failures are logged.
    pub(crate) async fn refresh_launch_skills(&self, id: AgentId) {
        if let Err(err) = self.try_refresh_launch_skills(id).await {
            tracing::warn!(%err, "skipped skill refresh after task start");
        }
    }

    async fn try_refresh_launch_skills(&self, id: AgentId) -> AppResult<()> {
        let agent = self.load_agent(id).await?;
        let Some(cwd) = agent.workspace().map(kas_domain::AgentWorkspace::cwd) else {
            return Ok(());
        };
        self.try_deliver_launch_skills(cwd, &agent).await
    }

    async fn try_deliver_launch_skills(&self, cwd: &Path, agent: &Agent) -> AppResult<()> {
        let Some(tooling) = self.tooling() else {
            return Ok(());
        };
        let Some(dir) = self.skills_dir_of(agent) else {
            return Ok(());
        };
        if !self.is_agent_worktree(cwd, agent).await? {
            return Ok(());
        }
        let chosen = self.launch_skills(agent).await?;
        write_skills(tooling.skill_files().as_ref(), cwd, &dir, &chosen).await
    }

    pub(super) async fn is_agent_worktree(&self, cwd: &Path, agent: &Agent) -> AppResult<bool> {
        let project = self.load_project(agent.project_id()).await?;
        Ok(cwd != project.root())
    }

    pub(super) fn provider_info(&self, agent: &Agent) -> Option<crate::ports::ProviderInfo> {
        self.deps
            .connector
            .providers()
            .into_iter()
            .find(|info| info.id == agent.model().provider)
    }

    fn skills_dest(cwd: &Path, dir: &str) -> AppResult<PathBuf> {
        if dir.is_empty() {
            return Err(AppError::Validation("provider skills dir is empty".into()));
        }
        for part in Path::new(dir).components() {
            match part {
                Component::Normal(_) | Component::CurDir => {}
                _ => {
                    return Err(AppError::Validation(
                        "provider skills dir must stay inside the worktree".into(),
                    ));
                }
            }
        }
        let dest = cwd.join(dir);
        if dest == cwd || !dest.starts_with(cwd) {
            return Err(AppError::Validation(
                "provider skills dir must stay inside the worktree".into(),
            ));
        }
        Ok(dest)
    }

    fn skills_dir_of(&self, agent: &Agent) -> Option<String> {
        self.provider_info(agent).and_then(|info| info.skills_dir)
    }

    async fn launch_skills(&self, agent: &Agent) -> AppResult<Vec<LaunchSkillRef>> {
        let Some(tooling) = self.tooling() else {
            return Ok(Vec::new());
        };
        if agent.kind() == AgentKind::Coordinator {
            return tooling
                .skills_for_role(agent.project_id(), agent.role())
                .await;
        }
        if let Some(task) = self.current_task(agent).await? {
            return tooling
                .skills_for_launch(agent.project_id(), agent.role(), task)
                .await;
        }
        tooling
            .skills_for_role(agent.project_id(), agent.role())
            .await
    }

    async fn current_task(&self, agent: &Agent) -> AppResult<Option<kas_domain::TaskId>> {
        for task in self.deps.tasks.list_by_project(agent.project_id()).await? {
            if task.assignee() == Some(agent.id())
                && matches!(task.status(), TaskStatus::InProgress)
            {
                return Ok(Some(task.id()));
            }
        }
        Ok(None)
    }
}

async fn write_skills(
    files: &dyn crate::ports::SkillFiles,
    cwd: &Path,
    dir: &str,
    chosen: &[LaunchSkillRef],
) -> AppResult<()> {
    if chosen.is_empty() {
        return files.remove(&AgentService::skills_dest(cwd, dir)?).await;
    }
    let keep: Vec<SkillName> = chosen.iter().map(|skill| skill.name.clone()).collect();
    for skill in chosen {
        files.materialize(&skill.dir, cwd, dir, &keep).await?;
    }
    Ok(())
}
