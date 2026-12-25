//! Pick a repository image as the project icon during onboarding.

use kas_domain::{ChangeKind, Project, ProjectIcon, RepoFindings, RepoId};

/// Largest image file offered as the project icon (the icon store's own cap).
const ICON_MAX_BYTES: u64 = 5 * 1024 * 1024;

/// The best usable PNG/JPEG, primary repo first, as a [`ChangeKind::SetProjectIcon`].
///
/// `None` when the project already has a non-default icon, when the user turned off
/// coordinator identity edits, or when no usable image was found.
pub(super) fn icon_item(
    project: &Project,
    findings: &[(RepoId, RepoFindings)],
) -> Option<ChangeKind> {
    if !matches!(project.icon(), ProjectIcon::Monogram) || !project.coordinator_can_edit_identity()
    {
        return None;
    }
    let primary = project.primary_repo().map(kas_domain::Repo::id);
    let mut ordered: Vec<&(RepoId, RepoFindings)> = findings.iter().collect();
    ordered.sort_by_key(|(repo, _)| Some(*repo) != primary);
    ordered.into_iter().find_map(|(repo, found)| {
        found
            .icons
            .iter()
            .find(|icon| icon.usable() && icon.size > 0 && icon.size <= ICON_MAX_BYTES)
            .map(|icon| ChangeKind::SetProjectIcon {
                repo: *repo,
                relative: icon.path.clone(),
            })
    })
}
