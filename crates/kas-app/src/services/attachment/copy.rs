//! Copy an unpacked attachment into a repository folder.

use super::service::AttachmentService;
use crate::ports::CopySummary;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{AttachmentId, ChangeKind, ProjectId, RepoId};
use std::path::{Path, PathBuf};

impl AttachmentService {
    /// Copies the unpacked tree of `id` into `repo`/`target`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the attachment or repo is missing or outside
    /// `scope`; [`AppError::Validation`] `"Unpack the attachment first"` when
    /// the archive is not unpacked, or when `overwrite` is false and the target
    /// folder already exists; domain errors for a bad `target`.
    pub async fn copy_unpacked(
        &self,
        scope: ProjectScope,
        id: AttachmentId,
        repo: RepoId,
        target: PathBuf,
        overwrite: bool,
    ) -> AppResult<CopySummary> {
        let (project, root) = self.copy_dest(scope, id, repo, &target).await?;
        let files = &self.deps.attachment_files;
        if !files.is_unpacked(project, id) {
            return Err(AppError::Validation("Unpack the attachment first".into()));
        }
        if !overwrite && files.target_exists(&root, &target) {
            return Err(AppError::Validation("Target folder already exists".into()));
        }
        files
            .copy_unpacked(project, id, &root, &target, overwrite)
            .await
    }

    /// Whether `repo`/`target` already exists for a copy of `id`.
    ///
    /// # Errors
    /// Same lookup and target checks as [`Self::copy_unpacked`], without requiring unpack.
    pub async fn copy_target_exists(
        &self,
        scope: ProjectScope,
        id: AttachmentId,
        repo: RepoId,
        target: PathBuf,
    ) -> AppResult<bool> {
        let (_, root) = self.copy_dest(scope, id, repo, &target).await?;
        Ok(self.deps.attachment_files.target_exists(&root, &target))
    }

    async fn copy_dest(
        &self,
        scope: ProjectScope,
        id: AttachmentId,
        repo: RepoId,
        target: &Path,
    ) -> AppResult<(ProjectId, PathBuf)> {
        validate_copy(id, repo, target)?;
        let attachment = self.get(scope, id).await?;
        let root = repo_root(&self.deps, attachment.project(), repo).await?;
        Ok((attachment.project(), root))
    }
}

fn validate_copy(id: AttachmentId, repo: RepoId, target: &Path) -> AppResult<()> {
    ChangeKind::CopyAttachment {
        attachment: id,
        name: String::new(),
        repo,
        target: target.to_path_buf(),
        overwrite: false,
    }
    .validate()?;
    Ok(())
}

/// Repo root after checking the repo belongs to `project`.
async fn repo_root(deps: &crate::Deps, project: ProjectId, repo: RepoId) -> AppResult<PathBuf> {
    let loaded = load_project(deps, project).await?;
    match loaded
        .repos()
        .iter()
        .find(|candidate| candidate.id() == repo)
    {
        Some(found) => Ok(found.path().to_path_buf()),
        None => Err(AppError::NotFound {
            entity: "repo",
            id: repo.to_string(),
        }),
    }
}
