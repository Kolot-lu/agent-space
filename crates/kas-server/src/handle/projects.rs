//! Project list/create/inspect/rescan/update/delete command handlers.

use super::{Handler, domain_failure, done, failure, map_project};
use crate::mapping;
use kas_app::{EditOrigin, NewProject};
use kas_domain::{ProjectDescription, ProjectName, ProjectPatch};
use kas_protocol::{CommandOutput, Outcome};
use std::path::PathBuf;

fn parsed_repo(repo: &kas_protocol::RepoId) -> Result<kas_domain::RepoId, kas_protocol::ApiError> {
    mapping::parse_repo_id(repo)
}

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
            Err(err) => return domain_failure(err),
        };
        let description = match parse_optional_description(description) {
            Ok(description) => description,
            Err(err) => return domain_failure(err),
        };
        let icon = match mapping::project_icon_in(icon.as_ref()) {
            Ok(icon) => icon,
            Err(err) => return domain_failure(err),
        };
        let input = NewProject {
            name,
            root: PathBuf::from(path),
            description,
            icon,
        };
        map_project(self.projects.create(input).await)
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
            map_project(self.projects.rescan(id).await)
        })
        .await
    }

    pub(super) async fn set_project_isolation(
        &self,
        project: kas_protocol::ProjectId,
        isolation: kas_protocol::IsolationMode,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            map_project(
                self.projects
                    .set_isolation(id, mapping::isolation_mode_in(isolation))
                    .await,
            )
        })
        .await
    }

    pub(super) async fn create_first_commit(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
    ) -> Outcome {
        let repo_id = match parsed_repo(&repo) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| async move {
            map_project(self.projects.create_first_commit(id, repo_id).await)
        })
        .await
    }

    pub(super) async fn set_repo_roles(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
        roles: Vec<String>,
    ) -> Outcome {
        let repo_id = match parsed_repo(&repo) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let roles = match roles
            .into_iter()
            .map(kas_domain::RoleName::new)
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(roles) => roles,
            Err(err) => return domain_failure(err),
        };
        self.with_project_id(project, |id| async move {
            map_project(self.projects.set_repo_roles(id, repo_id, roles).await)
        })
        .await
    }

    pub(super) async fn set_primary_repo(
        &self,
        project: kas_protocol::ProjectId,
        repo: kas_protocol::RepoId,
    ) -> Outcome {
        let repo_id = match parsed_repo(&repo) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| async move {
            map_project(self.projects.set_primary_repo(id, repo_id).await)
        })
        .await
    }

    pub(super) async fn delete_project(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.coordinator.remove_project(id).await {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
    }

    #[allow(clippy::option_option)]
    pub(super) async fn update_project(
        &self,
        project: kas_protocol::ProjectId,
        name: Option<String>,
        description: Option<Option<String>>,
        icon: Option<kas_protocol::ProjectIconInput>,
        storage_path: Option<Option<String>>,
    ) -> Outcome {
        let name = match name {
            Some(text) => match ProjectName::new(text) {
                Ok(name) => Some(name),
                Err(err) => return domain_failure(err),
            },
            None => None,
        };
        let description = match description {
            None => None,
            Some(None) => Some(None),
            Some(Some(text)) => match ProjectDescription::new(text) {
                Ok(description) => Some(Some(description)),
                Err(err) => return domain_failure(err),
            },
        };
        let icon = match icon {
            None => None,
            Some(input) => match mapping::project_icon_in(Some(&input)) {
                Ok(icon) => Some(icon),
                Err(err) => return domain_failure(err),
            },
        };
        let storage_path = match storage_path_patch(storage_path) {
            Ok(path) => path,
            Err(reason) => {
                return failure(kas_app::AppError::Validation(reason));
            }
        };
        let patch = ProjectPatch {
            name,
            description,
            icon,
            storage_path,
        };
        self.with_project_id(project, |id| async move {
            map_project(self.projects.update(id, patch, EditOrigin::User).await)
        })
        .await
    }

    pub(super) async fn set_project_icon_image(
        &self,
        project: kas_protocol::ProjectId,
        path: String,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            map_project(
                self.projects
                    .set_icon_image(id, PathBuf::from(path).as_path())
                    .await,
            )
        })
        .await
    }

    pub(super) async fn get_project_icon(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.projects.read_icon_image(id).await {
                Ok(bytes) => Outcome::Success {
                    output: CommandOutput::ProjectIcon {
                        mime: "image/png".into(),
                        data_base64: mapping::encode_base64(&bytes),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn undo_project_identity(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            map_project(self.projects.undo_identity(id, EditOrigin::User).await)
        })
        .await
    }

    pub(super) async fn set_project_coordinator_edits(
        &self,
        project: kas_protocol::ProjectId,
        enabled: bool,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            map_project(
                self.projects
                    .set_coordinator_can_edit_identity(id, enabled)
                    .await,
            )
        })
        .await
    }
}

#[allow(clippy::option_option)]
fn storage_path_patch(
    storage_path: Option<Option<String>>,
) -> Result<Option<Option<PathBuf>>, String> {
    match storage_path {
        None => Ok(None),
        Some(None) => Ok(Some(None)),
        Some(Some(text)) => {
            let path = PathBuf::from(text);
            if !path.is_absolute() {
                return Err("storage_path must be an absolute path".into());
            }
            Ok(Some(Some(path)))
        }
    }
}

fn parse_optional_description(
    description: Option<String>,
) -> Result<Option<ProjectDescription>, kas_domain::DomainError> {
    match description {
        Some(text) => Ok(Some(ProjectDescription::new(text)?)),
        None => Ok(None),
    }
}
