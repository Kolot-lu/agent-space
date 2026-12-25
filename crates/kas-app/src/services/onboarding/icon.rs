//! Pick a repository image as the project icon during onboarding.

use kas_domain::{ChangeKind, Project, ProjectIcon, RepoFindings, RepoId};

/// Largest image file offered as the project icon (the icon store's own cap).
const ICON_MAX_BYTES: u64 = 5 * 1024 * 1024;

/// The best usable PNG/JPEG of all repos, as a [`ChangeKind::SetProjectIcon`].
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
    // Best detector score across all repos; the primary repo wins ties, then the larger file.
    findings
        .iter()
        .flat_map(|(repo, found)| {
            found
                .icons
                .iter()
                .filter(|icon| icon.usable() && icon.size > 0 && icon.size <= ICON_MAX_BYTES)
                .map(move |icon| (*repo, icon))
        })
        .max_by_key(|(repo, icon)| (icon.score, Some(*repo) == primary, icon.size))
        .map(|(repo, icon)| ChangeKind::SetProjectIcon {
            repo,
            relative: icon.path.clone(),
        })
}
