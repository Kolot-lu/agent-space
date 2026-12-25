//! Item apply entry point, plus what is left of the removed `.env` import.
//!
//! [`ChangeKind::ImportSecrets`] items from older versions still load. They can no longer be
//! applied, but an import applied earlier can still be undone.

use super::ChangesetTargets;
use super::apply::apply_kind;
use crate::{AppError, AppResult, Deps};
use kas_domain::{ChangeAuthor, ChangeKind, ProjectId, SecretId, UndoData};

/// Why a legacy import item cannot be applied.
pub(crate) const IMPORT_REMOVED: &str =
    "Import from .env files was removed. Add the secret on the Secrets screen instead.";

/// Applies `kind`. A legacy import item fails with [`IMPORT_REMOVED`].
pub(super) async fn apply_item(
    deps: &Deps,
    targets: &ChangesetTargets,
    project: ProjectId,
    author: &ChangeAuthor,
    kind: &ChangeKind,
) -> AppResult<Option<UndoData>> {
    if matches!(kind, ChangeKind::ImportSecrets { .. }) {
        return Err(AppError::Validation(IMPORT_REMOVED.into()));
    }
    apply_kind(deps, targets, project, author, kind).await
}

/// Undo of an import applied by an older version: deletes the secrets it stored.
pub(super) async fn delete_imported(
    targets: &ChangesetTargets,
    project: ProjectId,
    secrets: &[SecretId],
) -> AppResult<()> {
    for id in secrets {
        match targets
            .secrets
            .delete(crate::ProjectScope::Project(project), *id)
            .await
        {
            Ok(()) | Err(AppError::NotFound { .. }) => {}
            Err(err) => return Err(err),
        }
    }
    Ok(())
}
