//! Apply and undo of [`ChangeKind::ImportPlan`] through the plan service.

use super::ChangesetTargets;
use crate::services::plan::ImportedIds;
use crate::{AppError, AppResult};
use kas_domain::{ChangeKind, ProjectId, UndoData};

fn unbound() -> AppError {
    AppError::Validation("plan import is not available".into())
}

pub(super) async fn apply_plan(
    targets: &ChangesetTargets,
    project: ProjectId,
    kind: &ChangeKind,
) -> AppResult<Option<UndoData>> {
    let ChangeKind::ImportPlan { plan, verdicts } = kind else {
        return Ok(None);
    };
    let service = targets.plan.get().ok_or_else(unbound)?;
    let ids = service.apply_import(project, plan, verdicts).await?;
    Ok(Some(UndoData::ImportedPlan {
        nodes: ids.nodes,
        phases: ids.phases,
        tasks: ids.tasks,
    }))
}

/// Returns `true` when `undo` was an import and has been reversed.
pub(super) async fn undo_plan(
    targets: &ChangesetTargets,
    project: ProjectId,
    undo: &UndoData,
) -> AppResult<bool> {
    let UndoData::ImportedPlan {
        nodes,
        phases,
        tasks,
    } = undo
    else {
        return Ok(false);
    };
    let service = targets.plan.get().ok_or_else(unbound)?;
    let ids = ImportedIds {
        nodes: nodes.clone(),
        phases: phases.clone(),
        tasks: tasks.clone(),
    };
    service.undo_import(project, &ids).await?;
    Ok(true)
}
