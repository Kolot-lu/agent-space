//! The name that places an agent's working copy: its folder and branch.
//!
//! It is the agent's name, except when a removed agent had that name: its folder and branch
//! stay on disk, so the new agent takes `name-2`, `name-3` and so on for both.

use super::AgentService;
use crate::{AppError, AppResult};
use kas_domain::{Agent, AgentName, Project};
use std::path::{Path, PathBuf};

const NAME_MAX_CHARS: usize = 32;

impl AgentService {
    pub(super) async fn working_copy_name(
        &self,
        project: &Project,
        zone: &Path,
        name: &AgentName,
    ) -> AppResult<AgentName> {
        let all = self.deps.agents.list_all_by_project(project.id()).await?;
        if !all
            .iter()
            .any(|agent| agent.is_removed() && agent.name() == name)
        {
            return Ok(name.clone());
        }
        let repos: Vec<PathBuf> = project
            .repos()
            .iter()
            .map(|repo| repo.path().to_path_buf())
            .collect();
        for number in 2..100_u32 {
            let suffix = format!("-{number}");
            let base: String = name
                .as_str()
                .chars()
                .take(NAME_MAX_CHARS - suffix.len())
                .collect();
            let candidate = AgentName::new(format!("{base}{suffix}"))?;
            let used = all
                .iter()
                .any(|agent| agent.name() == &candidate || working_copy_of(agent) == candidate);
            if !used
                && !self
                    .deps
                    .workspace
                    .agent_name_taken(zone, &candidate, &repos)
                    .await?
            {
                return Ok(candidate);
            }
        }
        Err(AppError::Conflict(format!(
            "no free folder name left for `{}`",
            name.as_str()
        )))
    }
}

/// The name in the paths of `agent`'s checkouts, `<zone>/worktrees/<name>/<repo>`.
pub(super) fn working_copy_of(agent: &Agent) -> AgentName {
    agent
        .workspace()
        .and_then(|workspace| {
            let checkouts = workspace.checkouts();
            let first = checkouts
                .iter()
                .chain(workspace.read_only_checkouts())
                .next()?;
            folder_name(&first.path)
        })
        .unwrap_or_else(|| agent.name().clone())
}

/// `<name>` of a path `.../worktrees/<name>/<repo>`.
fn folder_name(checkout: &Path) -> Option<AgentName> {
    let folder = checkout.parent()?;
    if folder.parent()?.file_name()? != "worktrees" {
        return None;
    }
    AgentName::new(folder.file_name()?.to_str()?).ok()
}
