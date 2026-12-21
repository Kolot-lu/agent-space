//! Fill changeset fields that the proposer may omit, before classification.

use super::ChangesetTargets;
use crate::AppResult;
use kas_domain::{ChangeAuthor, ChangeKind, ProjectId};

/// Fills `SetMcpServerRoles.from` from the stored server. User `AddMcpServer`
/// values that look secret move into the vault. Other authors may name vault
/// ids only; secret-looking plain values fail the propose.
pub(super) async fn normalize_kinds(
    targets: &ChangesetTargets,
    project: ProjectId,
    author: &ChangeAuthor,
    kinds: Vec<ChangeKind>,
) -> AppResult<Vec<ChangeKind>> {
    let mut out = Vec::with_capacity(kinds.len());
    for kind in kinds {
        out.push(normalize_one(targets, project, author, kind).await?);
    }
    Ok(out)
}

async fn normalize_one(
    targets: &ChangesetTargets,
    project: ProjectId,
    author: &ChangeAuthor,
    kind: ChangeKind,
) -> AppResult<ChangeKind> {
    match kind {
        ChangeKind::SetMcpServerRoles { name, roles, .. } => {
            let from = targets.tooling.stored_roles(project, &name).await?;
            Ok(ChangeKind::SetMcpServerRoles { name, from, roles })
        }
        ChangeKind::SetSkillRoles { name, roles, .. } => {
            let from = targets.tooling.stored_skill_roles(project, &name).await?;
            Ok(ChangeKind::SetSkillRoles { name, from, roles })
        }
        ChangeKind::AddMcpServer { input } => {
            let input = if matches!(author, ChangeAuthor::User) {
                targets.tooling.sanitize_input(project, input).await?
            } else {
                crate::ToolingService::reject_proposal_secrets(&input)?;
                input
            };
            Ok(ChangeKind::AddMcpServer { input })
        }
        other => Ok(other),
    }
}
