//! Project identity update, undo, icon image and coordinator switch.

use super::{EditOrigin, ProjectService};
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{Project, ProjectIcon, ProjectId, ProjectPatch};
use std::path::Path;

impl ProjectService {
    /// Applies a partial identity patch. Coordinator edits save a one-step undo record;
    /// user edits clear it. Coordinator edits fail when the per-project switch is off.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Validation`] when coordinator editing
    /// is off, domain errors, or storage failures.
    pub async fn update(
        &self,
        id: ProjectId,
        patch: ProjectPatch,
        by: EditOrigin,
    ) -> AppResult<Project> {
        let mut project = self.get(id).await?;
        refuse_coordinator_identity_edits(&project, by)?;
        match by {
            EditOrigin::Coordinator => {
                let previous = project.identity();
                self.deps.identity_undo.save(id, &previous).await?;
            }
            EditOrigin::User => {
                self.deps.identity_undo.clear(id).await?;
            }
        }
        project.apply_patch(patch);
        let project = self.save_and_publish(project).await?;
        if by == EditOrigin::Coordinator {
            self.deps
                .bus
                .publish(AppEvent::ProjectIdentityChangedByCoordinator {
                    project: project.clone(),
                });
        }
        Ok(project)
    }

    /// Restores the last coordinator identity edit, if any.
    ///
    /// Coordinator-origin undos fail when the per-project switch is off; user undos
    /// still work so the app Undo control remains available after the switch is turned off.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when there is no undo record or the project is
    /// missing, [`AppError::Validation`] when a coordinator undo is blocked by the switch,
    /// or storage failures.
    pub async fn undo_identity(&self, id: ProjectId, by: EditOrigin) -> AppResult<Project> {
        let mut project = self.get(id).await?;
        refuse_coordinator_identity_edits(&project, by)?;
        let previous =
            self.deps
                .identity_undo
                .take(id)
                .await?
                .ok_or_else(|| AppError::NotFound {
                    entity: "project_identity_undo",
                    id: id.to_string(),
                })?;
        project.restore_identity(previous);
        self.save_and_publish(project).await
    }

    /// Saves an uploaded PNG/JPEG as the project icon (user only).
    ///
    /// # Errors
    /// Returns validation from the assets port, [`AppError::NotFound`], or storage failures.
    pub async fn set_icon_image(&self, id: ProjectId, source: &Path) -> AppResult<Project> {
        let mut project = self.get(id).await?;
        let file = self.deps.project_assets.save_icon(id, source).await?;
        self.deps.identity_undo.clear(id).await?;
        project.set_icon(ProjectIcon::Image { file });
        self.save_and_publish(project).await
    }

    /// Turns coordinator identity editing on or off.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] or storage failures.
    pub async fn set_coordinator_can_edit_identity(
        &self,
        id: ProjectId,
        enabled: bool,
    ) -> AppResult<Project> {
        let mut project = self.get(id).await?;
        project.set_coordinator_can_edit_identity(enabled);
        self.save_and_publish(project).await
    }

    /// Reads the project's icon image bytes (PNG).
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] / [`AppError::Validation`] when the project has no
    /// image icon, or asset/storage failures.
    pub async fn read_icon_image(&self, id: ProjectId) -> AppResult<Vec<u8>> {
        let project = self.get(id).await?;
        let ProjectIcon::Image { file } = project.icon() else {
            return Err(AppError::NotFound {
                entity: "project_icon",
                id: id.to_string(),
            });
        };
        self.deps.project_assets.read_icon(id, file).await
    }
}

fn refuse_coordinator_identity_edits(project: &Project, by: EditOrigin) -> AppResult<()> {
    if by == EditOrigin::Coordinator && !project.coordinator_can_edit_identity() {
        return Err(AppError::Validation(
            "The user turned off coordinator edits for name, icon and description.".into(),
        ));
    }
    Ok(())
}
