//! Project command dispatch.

use super::Handler;
use kas_protocol::{Command, Outcome};

impl Handler {
    /// Handles project commands. Returns `None` when `command` is not a project command.
    pub(super) async fn handle_project_command(&self, command: &Command) -> Option<Outcome> {
        Some(match command {
            Command::ListProjects => self.list_projects().await,
            Command::CreateProject {
                name,
                path,
                description,
                icon,
            } => {
                self.create_project(
                    name.clone(),
                    path.clone(),
                    description.clone(),
                    icon.clone(),
                )
                .await
            }
            Command::InspectFolder { path } => self.inspect_folder(path.clone()).await,
            Command::RescanProject { id } => self.rescan_project(id.clone()).await,
            Command::SetProjectIsolation { id, isolation } => {
                self.set_project_isolation(id.clone(), *isolation).await
            }
            Command::CreateFirstCommit { id, repo } => {
                self.create_first_commit(id.clone(), repo.clone()).await
            }
            Command::SetRepoRoles {
                project,
                repo,
                roles,
            } => {
                self.set_repo_roles(project.clone(), repo.clone(), roles.clone())
                    .await
            }
            Command::SetRepoAccess {
                project,
                repo,
                role,
                access,
            } => {
                self.set_repo_access(project.clone(), repo.clone(), role.clone(), *access)
                    .await
            }
            Command::ResetRepoAccess {
                project,
                repo,
                role,
            } => {
                self.reset_repo_access(project.clone(), repo.clone(), role.clone())
                    .await
            }
            Command::SetPrimaryRepo { project, repo } => {
                self.set_primary_repo(project.clone(), repo.clone()).await
            }
            Command::AddRepo { project, path } => {
                self.add_repo(project.clone(), path.clone()).await
            }
            Command::RemoveRepo { project, repo } => {
                self.remove_repo(project.clone(), repo.clone()).await
            }
            Command::GetRepoStatus { project } => self.get_repo_status(project.clone()).await,
            Command::ListRepoFiles {
                project,
                query,
                limit,
            } => {
                self.list_repo_files(project.clone(), query.clone(), *limit)
                    .await
            }
            Command::UpdateProject {
                id,
                name,
                description,
                icon,
                storage_path,
            } => {
                self.update_project(
                    id.clone(),
                    name.clone(),
                    description.clone(),
                    icon.clone(),
                    storage_path.clone(),
                )
                .await
            }
            Command::SetProjectIconImage { id, path } => {
                self.set_project_icon_image(id.clone(), path.clone()).await
            }
            Command::GetProjectIcon { id } => self.get_project_icon(id.clone()).await,
            Command::UndoProjectIdentity { id } => self.undo_project_identity(id.clone()).await,
            Command::SetProjectCoordinatorEdits { id, enabled } => {
                self.set_project_coordinator_edits(id.clone(), *enabled)
                    .await
            }
            Command::DeleteProject { project } => self.delete_project(project.clone()).await,
            _ => return None,
        })
    }
}
