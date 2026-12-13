//! Project DTOs.

use kas_domain::{self as domain};
use kas_protocol::{self as wire, Project, ProjectRepo};

use super::time::unix_millis;

/// Maps a domain project to the wire DTO.
#[must_use]
pub(crate) fn project(project: &domain::Project) -> Project {
    Project {
        id: wire::ProjectId::new(project.id().to_string()),
        name: project.name().as_str().to_owned(),
        created_at: unix_millis(project.created_at()),
        repos: project.repos().iter().map(project_repo).collect(),
    }
}

fn project_repo(repo: &domain::Repo) -> ProjectRepo {
    ProjectRepo {
        id: wire::RepoId::new(repo.id().to_string()),
        name: repo.name().as_str().to_owned(),
        path: repo.path().to_string_lossy().into_owned(),
        default_branch: repo.default_branch().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::{ProjectId, ProjectName, Repo, RepoId, RepoName};
    use std::path::PathBuf;
    use time::OffsetDateTime;
    use uuid::Uuid;

    #[test]
    fn project_maps_repos_with_lossy_paths() {
        let project_id = ProjectId::from_uuid(Uuid::from_u128(10));
        let mut domain_project = domain::Project::new(
            project_id,
            ProjectName::new("Demo").unwrap(),
            OffsetDateTime::UNIX_EPOCH,
        );
        let repo = Repo::new(
            RepoId::from_uuid(Uuid::from_u128(1)),
            project_id,
            RepoName::new("main").unwrap(),
            PathBuf::from("/tmp/demo"),
            "main".into(),
            None,
            Vec::new(),
        )
        .unwrap();
        domain_project.set_repos(vec![repo]).unwrap();

        let wire = project(&domain_project);
        assert_eq!(wire.name, "Demo");
        assert_eq!(wire.repos.len(), 1);
        assert_eq!(wire.repos[0].name, "main");
        assert_eq!(wire.repos[0].path, "/tmp/demo");
        assert_eq!(wire.repos[0].default_branch, "main");
        assert_eq!(
            wire.repos[0].id.as_str(),
            domain_project.repos()[0].id().to_string()
        );
    }
}
