//! Apply and undo [`ChangeKind::SetProjectIcon`](kas_domain::ChangeKind::SetProjectIcon).

use super::normalize::find_repo;
use crate::services::ProjectService;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult, Deps, EditOrigin};
use kas_domain::{
    ChangeAuthor, ChangeKind, ProjectIcon, ProjectId, ProjectPatch, RepoId, UndoData,
};
use std::path::Path;

/// Saves a repo image as the project icon over the default monogram.
///
/// Non-user authors need the project's "coordinator may change identity" switch.
pub(super) async fn apply_icon(
    deps: &Deps,
    project: ProjectId,
    author: &ChangeAuthor,
    repo: RepoId,
    relative: &Path,
) -> AppResult<Option<UndoData>> {
    ChangeKind::SetProjectIcon {
        repo,
        relative: relative.to_path_buf(),
    }
    .validate()?;
    let loaded = load_project(deps, project).await?;
    if !matches!(author, ChangeAuthor::User) && !loaded.coordinator_can_edit_identity() {
        return Err(AppError::Validation(
            "the user turned off coordinator edits for name, icon and description".into(),
        ));
    }
    let previous = loaded.icon().clone();
    if !matches!(previous, ProjectIcon::Monogram) {
        return Err(AppError::Validation(
            "the project already has its own icon; only the default icon is replaced".into(),
        ));
    }
    let source = find_repo(&loaded, repo)?.path().join(relative);
    ProjectService::new(deps.clone())
        .set_icon_image(project, &source)
        .await?;
    Ok(Some(UndoData::ProjectIcon { previous }))
}

/// Restores the icon stored before [`apply_icon`]. Returns `false` for other payloads.
pub(super) async fn undo_icon(deps: &Deps, project: ProjectId, undo: &UndoData) -> AppResult<bool> {
    let UndoData::ProjectIcon { previous } = undo else {
        return Ok(false);
    };
    ProjectService::new(deps.clone())
        .update(
            project,
            ProjectPatch {
                name: None,
                description: None,
                icon: Some(previous.clone()),
                storage_path: None,
            },
            EditOrigin::User,
        )
        .await?;
    Ok(true)
}
