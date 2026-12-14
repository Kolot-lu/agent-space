//! Project list/create/inspect/rescan/delete command handlers.

use super::{Handler, done, failure, project_saved};
use crate::mapping;
use kas_app::{AppError, NewProject};
use kas_domain::{ProjectDescription, ProjectName};
use kas_protocol::{CommandOutput, Outcome};
use std::path::PathBuf;

impl Handler {
    pub(super) async fn list_projects(&self) -> Outcome {
        match self.projects.list().await {
            Ok(projects) => Outcome::Success {
                output: CommandOutput::Projects {
                    projects: projects.iter().map(mapping::project).collect(),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn create_project(
        &self,
        name: String,
        path: String,
        description: Option<String>,
        icon: Option<kas_protocol::ProjectIconInput>,
    ) -> Outcome {
        let name = match ProjectName::new(name) {
            Ok(name) => name,
            Err(err) => {
                return Outcome::Failure {
                    error: mapping::api_error(AppError::Domain(err)),
                };
            }
        };
        let description = match description {
            Some(text) => match ProjectDescription::new(text) {
                Ok(description) => Some(description),
                Err(err) => {
                    return Outcome::Failure {
                        error: mapping::api_error(AppError::Domain(err)),
                    };
                }
            },
            None => None,
        };
        let icon = match mapping::project_icon_in(icon.as_ref()) {
            Ok(icon) => icon,
            Err(err) => {
                return Outcome::Failure {
                    error: mapping::api_error(AppError::Domain(err)),
                };
            }
        };
        let input = NewProject {
            name,
            root: PathBuf::from(path),
            description,
            icon,
        };
        match self.projects.create(input).await {
            Ok(project) => project_saved(&project),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn inspect_folder(&self, path: String) -> Outcome {
        match self
            .projects
            .inspect_folder(PathBuf::from(path).as_path())
            .await
        {
            Ok(scan) => Outcome::Success {
                output: CommandOutput::FolderScan {
                    scan: mapping::folder_scan(&scan),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn rescan_project(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.projects.rescan(id).await {
                Ok(project) => project_saved(&project),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn set_project_isolation(
        &self,
        project: kas_protocol::ProjectId,
        isolation: kas_protocol::IsolationMode,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self
                .projects
                .set_isolation(id, mapping::isolation_mode_in(isolation))
                .await
            {
                Ok(project) => project_saved(&project),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn create_first_commit(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
    ) -> Outcome {
        let repo_id = match mapping::parse_repo_id(&repo) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| async move {
            match self.projects.create_first_commit(id, repo_id).await {
                Ok(project) => project_saved(&project),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn delete_project(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.projects.delete(id).await {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
    }
}
