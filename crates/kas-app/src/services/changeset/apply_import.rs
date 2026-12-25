//! Apply [`ChangeKind::ImportSecrets`] key by key, keeping what was stored when some keys fail.

use super::ChangesetTargets;
use super::apply::apply_kind;
use crate::services::secrets::{EnvImport, EnvImportItem};
use crate::{AppError, AppResult, Deps};
use kas_domain::{ChangeAuthor, ChangeKind, ProjectId, SecretId, SecretImportItem, UndoData};

/// Result of applying one item: undo data for what changed, and why it is incomplete.
pub(super) struct ItemOutcome {
    /// Undo payload for everything the item changed so far.
    pub undo: Option<UndoData>,
    /// Set when part of the item failed; the item stays Failed and Retry redoes the rest.
    pub failure: Option<String>,
}

/// Applies `kind`. `previous` is undo data kept from an earlier, partly applied attempt.
pub(super) async fn apply_item(
    deps: &Deps,
    targets: &ChangesetTargets,
    project: ProjectId,
    author: &ChangeAuthor,
    kind: &ChangeKind,
    previous: Option<&UndoData>,
) -> AppResult<ItemOutcome> {
    if matches!(kind, ChangeKind::ImportSecrets { .. }) {
        return import_secrets(targets, project, kind, previous).await;
    }
    let undo = apply_kind(deps, targets, project, author, kind).await?;
    Ok(ItemOutcome {
        undo,
        failure: None,
    })
}

async fn import_secrets(
    targets: &ChangesetTargets,
    project: ProjectId,
    kind: &ChangeKind,
    previous: Option<&UndoData>,
) -> AppResult<ItemOutcome> {
    let ChangeKind::ImportSecrets {
        repo,
        relative,
        env,
        items,
        delete_source,
    } = kind
    else {
        return Err(AppError::Validation(
            "expected an import-secrets item".into(),
        ));
    };
    // Keys stored by an earlier attempt already exist, so a retry skips them and only the
    // keys that failed are imported again.
    let result = targets
        .secrets
        .import_env(
            project,
            EnvImport {
                repo: *repo,
                relative: relative.clone(),
                env: env.clone(),
                items: items.iter().map(import_item).collect(),
                overwrite: false,
                delete_source: *delete_source,
            },
        )
        .await?;
    let mut secrets: Vec<SecretId> = match previous {
        Some(UndoData::DeleteSecrets { secrets }) => secrets.clone(),
        _ => Vec::new(),
    };
    if !result.imported.is_empty() {
        let listed = targets
            .secrets
            .list(project, Some(*repo), Some(env.clone()))
            .await?;
        for secret in listed {
            if result.imported.iter().any(|name| name == secret.name())
                && !secrets.contains(&secret.id())
            {
                secrets.push(secret.id());
            }
        }
    }
    Ok(ItemOutcome {
        undo: Some(UndoData::DeleteSecrets { secrets }),
        failure: result.failure_summary(),
    })
}

fn import_item(item: &SecretImportItem) -> EnvImportItem {
    EnvImportItem {
        name: item.name.clone(),
        description: item.description.clone(),
    }
}

/// Deletes secrets an import stored; already removed ones are fine.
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
