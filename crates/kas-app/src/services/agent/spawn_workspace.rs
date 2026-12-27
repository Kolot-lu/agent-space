//! Worktree isolation at spawn: one checkout per assigned repo that has commits.

use super::AgentService;
use crate::{AppError, AppResult};
use kas_domain::{AgentName, AgentWorkspace, IsolationMode, Project, Repo, RepoCheckout, RoleName};
use std::path::PathBuf;

impl AgentService {
    pub(super) async fn resolve_spawn_workspace(
        &self,
        project: &Project,
        agent_name: &AgentName,
        role: &RoleName,
    ) -> AppResult<(AgentWorkspace, PathBuf, Option<String>)> {
        match project.isolation() {
            IsolationMode::InPlace => {
                let cwd = project.root().to_path_buf();
                Ok((AgentWorkspace::InPlace { cwd: cwd.clone() }, cwd, None))
            }
            IsolationMode::Worktrees => self.spawn_role_worktrees(project, agent_name, role).await,
        }
    }

    async fn spawn_role_worktrees(
        &self,
        project: &Project,
        agent_name: &AgentName,
        role: &RoleName,
    ) -> AppResult<(AgentWorkspace, PathBuf, Option<String>)> {
        let scan = self.deps.folder_scanner.scan(project.root()).await?;
        let assigned = project.repos_for_role(role);
        if assigned.is_empty() && !project.repos().is_empty() {
            if project.read_repos_for_role(role).is_empty() {
                return Err(no_access(role));
            }
            return self.spawn_read_only(project, agent_name, role, &scan).await;
        }
        let (committed, skipped) = split_committed(&assigned, &scan);
        if committed.is_empty() {
            return Err(AppError::Validation("repository has no commits yet".into()));
        }
        self.refuse_if_disk_paused(project)?;
        let zone = self.zone_for(project).await?;
        let agent_name = &self.working_copy_name(project, &zone, agent_name).await?;
        let (cwd_repo, others_repos) = pick_cwd_repo(project, role, &committed)?;
        let cwd = self
            .deps
            .workspace
            .create_worktree(&zone, agent_name, cwd_repo.path())
            .await?;
        let others = self
            .create_other_checkouts(&zone, agent_name, &others_repos)
            .await?;
        let (read_only, dirty) = self
            .create_read_snapshots(project, &zone, agent_name, role, &scan)
            .await?;
        let warning = join_warnings([skip_warning(&skipped), dirty_warning(&dirty)]);
        Ok((
            AgentWorkspace::Worktree {
                cwd: cwd.clone(),
                repo: cwd_repo.id(),
                others,
                read_only,
            },
            cwd,
            warning,
        ))
    }

    /// A role that writes nowhere starts inside its first snapshot.
    async fn spawn_read_only(
        &self,
        project: &Project,
        agent_name: &AgentName,
        role: &RoleName,
        scan: &crate::ports::FolderScan,
    ) -> AppResult<(AgentWorkspace, PathBuf, Option<String>)> {
        self.refuse_if_disk_paused(project)?;
        let zone = self.zone_for(project).await?;
        let agent_name = &self.working_copy_name(project, &zone, agent_name).await?;
        let (read_only, dirty) = self
            .create_read_snapshots(project, &zone, agent_name, role, scan)
            .await?;
        let Some(cwd) = read_only.first().map(|snapshot| snapshot.path.clone()) else {
            return Err(AppError::Validation("repository has no commits yet".into()));
        };
        Ok((
            AgentWorkspace::ReadOnly {
                cwd: cwd.clone(),
                read_only,
            },
            cwd,
            dirty_warning(&dirty),
        ))
    }

    /// Detached snapshots of the repos `role` may only read. Returns the dirty ones' names too.
    async fn create_read_snapshots(
        &self,
        project: &Project,
        zone: &std::path::Path,
        agent_name: &AgentName,
        role: &RoleName,
        scan: &crate::ports::FolderScan,
    ) -> AppResult<(Vec<RepoCheckout>, Vec<String>)> {
        let mut snapshots = Vec::new();
        let mut dirty = Vec::new();
        for repo in project.read_repos_for_role(role) {
            if !repo_has_commits(repo, scan) {
                continue;
            }
            let made = self
                .deps
                .workspace
                .create_snapshot(zone, agent_name, repo.path(), repo.default_branch())
                .await?;
            if made.kept_dirty {
                dirty.push(repo.name().as_str().to_owned());
            }
            snapshots.push(RepoCheckout {
                repo: repo.id(),
                path: made.path,
            });
        }
        Ok((snapshots, dirty))
    }

    async fn create_other_checkouts(
        &self,
        zone: &std::path::Path,
        agent_name: &AgentName,
        repos: &[&Repo],
    ) -> AppResult<Vec<RepoCheckout>> {
        let mut others = Vec::with_capacity(repos.len());
        for repo in repos {
            let path = self
                .deps
                .workspace
                .create_worktree(zone, agent_name, repo.path())
                .await?;
            others.push(RepoCheckout {
                repo: repo.id(),
                path,
            });
        }
        Ok(others)
    }

    pub(super) fn remember_spawn_warning(
        &self,
        agent: kas_domain::AgentId,
        warning: Option<String>,
    ) {
        let Some(warning) = warning else {
            return;
        };
        if let Ok(mut map) = self.spawn_warnings.lock() {
            map.insert(agent, warning);
        }
    }

    /// Takes the spawn warning naming repos skipped because they had no commits, if any.
    ///
    /// Removes the entry so repeated reads do not keep the warning forever.
    #[must_use]
    pub fn spawn_warning(&self, agent: kas_domain::AgentId) -> Option<String> {
        self.spawn_warnings
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&agent))
    }

    pub(super) fn clear_spawn_warning(&self, agent: kas_domain::AgentId) {
        if let Ok(mut map) = self.spawn_warnings.lock() {
            map.remove(&agent);
        }
    }
}

fn no_access(role: &RoleName) -> AppError {
    AppError::Validation(format!(
        "role {role} has no access to any repository: set Write or Read for it under \
         Project settings → Repositories"
    ))
}

fn split_committed<'a>(
    assigned: &[&'a Repo],
    scan: &crate::ports::FolderScan,
) -> (Vec<&'a Repo>, Vec<&'a Repo>) {
    let mut committed = Vec::new();
    let mut skipped = Vec::new();
    for repo in assigned {
        if repo_has_commits(repo, scan) {
            committed.push(*repo);
        } else {
            skipped.push(*repo);
        }
    }
    (committed, skipped)
}

fn repo_has_commits(repo: &Repo, scan: &crate::ports::FolderScan) -> bool {
    scan.repos
        .iter()
        .any(|detected| detected.path.as_path() == repo.path() && detected.has_commits)
}

fn pick_cwd_repo<'a>(
    project: &Project,
    role: &RoleName,
    committed: &[&'a Repo],
) -> AppResult<(&'a Repo, Vec<&'a Repo>)> {
    let preferred = project.agent_primary_repo(role).and_then(|primary| {
        committed
            .iter()
            .copied()
            .find(|repo| repo.id() == primary.id())
    });
    let cwd = preferred
        .or_else(|| committed.first().copied())
        .ok_or_else(|| AppError::Validation("repository has no commits yet".into()))?;
    let others = committed
        .iter()
        .copied()
        .filter(|repo| repo.id() != cwd.id())
        .collect();
    Ok((cwd, others))
}

fn skip_warning(skipped: &[&Repo]) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let names = skipped
        .iter()
        .map(|repo| repo.name().as_str())
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!("skipped repos without commits: {names}"))
}

fn dirty_warning(dirty: &[String]) -> Option<String> {
    if dirty.is_empty() {
        return None;
    }
    Some(format!(
        "read-only snapshot has local changes and was not refreshed: {}",
        dirty.join(", ")
    ))
}

fn join_warnings(parts: [Option<String>; 2]) -> Option<String> {
    let text = parts.into_iter().flatten().collect::<Vec<_>>().join("; ");
    (!text.is_empty()).then_some(text)
}
