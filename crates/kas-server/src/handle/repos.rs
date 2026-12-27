//! Repository commands of a project: roles, primary, add, remove and status.

use super::{Handler, domain_failure, failure, map_project};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome};
use std::path::PathBuf;

impl Handler {
    /// Parses the wire repo id, resolves the project and runs `f` on both.
    pub(super) async fn with_repo<F, Fut>(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
        f: F,
    ) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId, kas_domain::RepoId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        let repo_id = match mapping::parse_repo_id(&repo) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| f(id, repo_id)).await
    }

    pub(super) async fn set_repo_roles(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
        roles: Vec<String>,
    ) -> Outcome {
        let roles = match roles
            .into_iter()
            .map(kas_domain::RoleName::new)
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(roles) => roles,
            Err(err) => return domain_failure(err),
        };
        self.with_repo(project, repo, |id, repo_id| async move {
            map_project(self.projects.set_repo_roles(id, repo_id, roles).await)
        })
        .await
    }

    pub(super) async fn set_repo_access(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
        role: String,
        access: kas_protocol::RepoAccess,
    ) -> Outcome {
        let role = match kas_domain::RoleName::new(role) {
            Ok(role) => role,
            Err(err) => return domain_failure(err),
        };
        let access = mapping::repo_access_in(access);
        let projects = &self.projects;
        self.with_repo(project, repo, |id, repo_id| async move {
            map_project(projects.set_repo_access(id, repo_id, &role, access).await)
        })
        .await
    }

    pub(super) async fn reset_repo_access(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
        role: String,
    ) -> Outcome {
        let role = match kas_domain::RoleName::new(role) {
            Ok(role) => role,
            Err(err) => return domain_failure(err),
        };
        let projects = &self.projects;
        self.with_repo(project, repo, |id, repo_id| async move {
            map_project(projects.reset_repo_access(id, repo_id, &role).await)
        })
        .await
    }

    pub(super) async fn set_primary_repo(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
    ) -> Outcome {
        self.with_repo(project, repo, |id, repo_id| async move {
            map_project(self.projects.set_primary_repo(id, repo_id).await)
        })
        .await
    }

    pub(super) async fn add_repo(&self, project: kas_protocol::ProjectId, path: String) -> Outcome {
        let path = PathBuf::from(path);
        self.with_project_id(project, |id| async move {
            map_project(self.projects.add_repo(id, path.as_path()).await)
        })
        .await
    }

    pub(super) async fn remove_repo(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
    ) -> Outcome {
        self.with_repo(project, repo, |id, repo_id| async move {
            map_project(self.projects.remove_repo(id, repo_id).await)
        })
        .await
    }

    pub(super) async fn list_repo_files(
        &self,
        project: kas_protocol::ProjectId,
        query: Option<String>,
        limit: Option<u32>,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            let limit = limit.and_then(|n| usize::try_from(n).ok());
            match self
                .onboarding
                .search_files(id, query.as_deref().unwrap_or(""), limit)
                .await
            {
                Ok(paths) => Outcome::Success {
                    output: CommandOutput::RepoFiles { paths },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_repo_status(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.projects.repo_statuses(id).await {
                Ok(rows) => Outcome::Success {
                    output: CommandOutput::RepoStatuses {
                        statuses: rows
                            .into_iter()
                            .map(|(repo, status)| kas_protocol::RepoStatusDto {
                                repo: kas_protocol::RepoId::new(repo.to_string()),
                                dirty_files: status.dirty_files,
                                ahead: status.ahead,
                                behind: status.behind,
                            })
                            .collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}
