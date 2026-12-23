//! Refuses edit permission prompts that target a read-only repo snapshot.

use super::permissions::looks_like_edit;
use crate::ports::PermissionPrompt;
use kas_domain::{Agent, PermissionOptionKind, Project};

/// A prompt the policy answers with a reject option.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Refusal {
    /// First reject option of the prompt.
    pub(super) option_id: String,
    /// Activity text: `Refused: <repo> is read-only for <role>`.
    pub(super) message: String,
}

/// Returns a refusal when `prompt` looks like an edit and any of its paths lies inside one of the
/// agent's read-only snapshots. `None` when it does not, or when no reject option is offered
/// (the prompt then stays with the user).
pub(super) fn read_only_refusal(
    project: &Project,
    agent: &Agent,
    prompt: &PermissionPrompt,
) -> Option<Refusal> {
    if prompt.paths.is_empty() || !looks_like_edit(prompt) {
        return None;
    }
    let snapshots = agent.workspace()?.read_only_checkouts();
    let hit = snapshots.iter().find(|snapshot| {
        prompt
            .paths
            .iter()
            .any(|path| path.starts_with(&snapshot.path))
    })?;
    let option_id = prompt.options.iter().find_map(|option| {
        matches!(
            option.kind,
            PermissionOptionKind::RejectOnce | PermissionOptionKind::RejectAlways
        )
        .then(|| option.id.clone())
    })?;
    let repo = project
        .repos()
        .iter()
        .find(|repo| repo.id() == hit.repo)
        .map_or("repo", |repo| repo.name().as_str());
    Some(Refusal {
        option_id,
        message: format!("Refused: {repo} is read-only for {}", agent.role().as_str()),
    })
}
