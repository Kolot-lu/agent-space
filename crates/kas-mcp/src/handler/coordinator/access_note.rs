//! Tells the caller that a repository access change reaches open agents only at their next start.

use kas_domain::{Agent, ChangeKind, RoleName};

/// Names the open agents whose role `kinds` touch; `None` when there are none.
pub(super) fn open_agents_note(kinds: &[ChangeKind], agents: &[Agent]) -> Option<String> {
    let affected = |role: &RoleName| {
        kinds.iter().any(|kind| match kind {
            ChangeKind::SetRepoAccess { role: changed, .. } => changed == role,
            // Which roles these move depends on the other repos, so every open agent is named.
            ChangeKind::SetRepoRoles { .. } | ChangeKind::SetPrimaryRepo { .. } => true,
            _ => false,
        })
    };
    let names: Vec<&str> = agents
        .iter()
        .filter(|agent| !agent.status().is_terminal() && affected(agent.role()))
        .map(|agent| agent.name().as_str())
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "note: open agents keep their checkouts; repository access changes apply at the next \
             start ({})",
            names.join(", ")
        )
    })
}
