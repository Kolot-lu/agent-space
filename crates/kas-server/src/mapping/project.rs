//! Project DTOs.

use kas_domain::{self as domain};
use kas_protocol::{
    self as wire, FolderScan, IconColor, IsolationMode, Project, ProjectIcon, ProjectIconInput,
    ProjectRepo, RepoAccess,
};

use super::time::unix_millis;

/// Maps a domain project to the wire DTO.
#[must_use]
pub(crate) fn project(project: &domain::Project) -> Project {
    Project {
        id: wire::ProjectId::new(project.id().to_string()),
        name: project.name().as_str().to_owned(),
        created_at: unix_millis(project.created_at()),
        root: project.root().to_string_lossy().into_owned(),
        description: project.description().map(|d| d.as_str().to_owned()),
        icon: project_icon(project.id(), project.icon()),
        isolation: isolation_mode_out(project.isolation()),
        coordinator_can_edit_identity: project.coordinator_can_edit_identity(),
        repos: {
            let primary = project.primary_repo().map(domain::Repo::id);
            project
                .repos()
                .iter()
                .map(|repo| project_repo(repo, primary))
                .collect()
        },
        storage_path: project
            .storage_path()
            .map(|path| path.to_string_lossy().into_owned()),
        moved: project.moved().map(|moved| wire::ProjectMovedDto {
            device: wire::MoveDevice {
                id: moved.device_id.clone(),
                name: moved.device_name.clone(),
            },
            at: unix_millis(moved.at),
        }),
    }
}

/// Maps a wire isolation mode into the domain type.
#[must_use]
pub(crate) fn isolation_mode_in(mode: IsolationMode) -> domain::IsolationMode {
    match mode {
        IsolationMode::InPlace => domain::IsolationMode::InPlace,
        IsolationMode::Worktrees => domain::IsolationMode::Worktrees,
    }
}

fn isolation_mode_out(mode: domain::IsolationMode) -> IsolationMode {
    match mode {
        domain::IsolationMode::InPlace => IsolationMode::InPlace,
        domain::IsolationMode::Worktrees => IsolationMode::Worktrees,
    }
}

/// Maps an app folder scan to the wire DTO.
#[must_use]
pub(crate) fn folder_scan(scan: &kas_app::FolderScan) -> FolderScan {
    FolderScan {
        root: scan.root.to_string_lossy().into_owned(),
        root_is_repo: scan.root_is_repo,
        repos: scan
            .repos
            .iter()
            .map(|repo| wire::DetectedRepo {
                path: repo.path.to_string_lossy().into_owned(),
                default_branch: repo.default_branch.clone(),
                has_commits: repo.has_commits,
                remote: repo.remote.clone(),
            })
            .collect(),
        has_other_files: scan.has_other_files,
    }
}

/// Parses an optional wire icon into the domain type (defaults to monogram).
///
/// # Errors
/// Returns a domain error when emoji validation fails.
pub(crate) fn project_icon_in(
    icon: Option<&ProjectIconInput>,
) -> Result<domain::ProjectIcon, domain::DomainError> {
    match icon {
        None | Some(ProjectIconInput::Monogram) => Ok(domain::ProjectIcon::Monogram),
        Some(ProjectIconInput::Emoji { emoji, color }) => {
            domain::ProjectIcon::emoji(emoji.clone(), icon_color_in(*color))
        }
    }
}

fn project_icon(id: domain::ProjectId, icon: &domain::ProjectIcon) -> ProjectIcon {
    match icon {
        domain::ProjectIcon::Monogram => ProjectIcon::Monogram,
        domain::ProjectIcon::Emoji { emoji, color } => ProjectIcon::Emoji {
            emoji: emoji.clone(),
            color: icon_color_out(*color),
        },
        domain::ProjectIcon::Image { file } => ProjectIcon::Image {
            url: format!("kas-data://projects/{id}/{file}"),
        },
    }
}

fn icon_color_out(color: domain::IconColor) -> IconColor {
    match color {
        domain::IconColor::Gray => IconColor::Gray,
        domain::IconColor::Red => IconColor::Red,
        domain::IconColor::Orange => IconColor::Orange,
        domain::IconColor::Amber => IconColor::Amber,
        domain::IconColor::Green => IconColor::Green,
        domain::IconColor::Teal => IconColor::Teal,
        domain::IconColor::Blue => IconColor::Blue,
        domain::IconColor::Indigo => IconColor::Indigo,
        domain::IconColor::Purple => IconColor::Purple,
        domain::IconColor::Pink => IconColor::Pink,
    }
}

fn icon_color_in(color: IconColor) -> domain::IconColor {
    // Same snake_case wire tags on both enums; round-trip avoids a mirrored match.
    serde_json::from_value(serde_json::to_value(color).unwrap_or_default())
        .unwrap_or(domain::IconColor::Gray)
}

/// Wire access → domain access.
pub(crate) fn repo_access_in(access: RepoAccess) -> domain::RepoAccess {
    match access {
        RepoAccess::Write => domain::RepoAccess::Write,
        RepoAccess::Read => domain::RepoAccess::Read,
        RepoAccess::None => domain::RepoAccess::None,
    }
}

/// Domain access → wire access.
pub(crate) fn repo_access_out(access: domain::RepoAccess) -> RepoAccess {
    match access {
        domain::RepoAccess::Write => RepoAccess::Write,
        domain::RepoAccess::Read => RepoAccess::Read,
        domain::RepoAccess::None => RepoAccess::None,
    }
}

pub(crate) fn project_repo(repo: &domain::Repo, primary: Option<domain::RepoId>) -> ProjectRepo {
    ProjectRepo {
        id: wire::RepoId::new(repo.id().to_string()),
        name: repo.name().as_str().to_owned(),
        path: repo.path().to_string_lossy().into_owned(),
        default_branch: repo.default_branch().to_owned(),
        roles: repo
            .roles()
            .iter()
            .map(|role| role.as_str().to_owned())
            .collect(),
        primary: primary == Some(repo.id()),
        readers: repo
            .readers()
            .iter()
            .map(|role| role.as_str().to_owned())
            .collect(),
        denied: repo
            .denied()
            .iter()
            .map(|role| role.as_str().to_owned())
            .collect(),
        remote: repo.remote().map(str::to_owned),
        merge_checks: repo
            .merge_checks()
            .iter()
            .map(|check| kas_protocol::MergeCheckDto {
                name: check.name().to_owned(),
                argv: check.argv().to_vec(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::test_support::abs_path;
    use kas_domain::{ProjectId, ProjectName, Repo, RepoId, RepoName};
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn demo_project() -> domain::Project {
        let project_id = ProjectId::from_uuid(Uuid::from_u128(10));
        let mut domain_project = domain::Project::new(
            project_id,
            ProjectName::new("Demo").unwrap(),
            OffsetDateTime::UNIX_EPOCH,
        );
        let root = abs_path("demo");
        domain_project.set_root(root.clone()).unwrap();
        let repo = Repo::new(
            RepoId::from_uuid(Uuid::from_u128(1)),
            project_id,
            RepoName::new("main").unwrap(),
            root,
            "main".into(),
            None,
            Vec::new(),
        )
        .unwrap();
        domain_project.set_repos(vec![repo]).unwrap();
        domain_project
    }

    #[test]
    fn project_maps_repos_root_and_image_icon() {
        let mut domain_project = demo_project();
        let expected_root = domain_project.root().to_string_lossy().into_owned();
        let wire = project(&domain_project);
        assert_eq!(wire.name, "Demo");
        assert_eq!(wire.root, expected_root);
        assert_eq!(wire.isolation, IsolationMode::InPlace);
        assert_eq!(wire.icon, ProjectIcon::Monogram);
        assert_eq!(wire.repos.len(), 1);
        assert_eq!(wire.repos[0].path, expected_root);
        domain_project.set_icon(domain::ProjectIcon::Image {
            file: "icon.png".into(),
        });
        let with_image = project(&domain_project);
        assert_eq!(
            with_image.icon,
            ProjectIcon::Image {
                url: format!("kas-data://projects/{}/icon.png", domain_project.id()),
            }
        );
    }
}
