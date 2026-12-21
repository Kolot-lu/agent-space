//! Repo-qualified paths: `name:path` when a project has several repos.

use crate::{DomainError, Project, RepoId};

/// A path inside one repository of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoPath {
    /// Repository that owns the path.
    pub repo: RepoId,
    /// Path relative to that repo, `/`-separated. Empty means the repo root.
    pub path: String,
}

/// When `text` starts with a project repo name and `:`, returns that repo and the rest.
#[must_use]
pub fn repo_prefix<'a>(project: &Project, text: &'a str) -> Option<(RepoId, &'a str)> {
    let (prefix, rest) = text.split_once(':')?;
    let repo = project.repo_by_name(prefix)?;
    Some((repo.id(), rest))
}

/// Parses `text` as `name:path` when the prefix is a repo name; otherwise a path in the primary repo.
///
/// # Errors
/// Returns [`DomainError::Invalid`] when the project has no repository.
pub fn parse_repo_path(project: &Project, text: &str) -> Result<RepoPath, DomainError> {
    if let Some((repo, rest)) = repo_prefix(project, text) {
        return Ok(RepoPath {
            repo,
            path: slash_path(rest),
        });
    }
    let repo = project.primary_repo().ok_or(DomainError::Invalid {
        field: "path",
        reason: "project has no repository",
    })?;
    Ok(RepoPath {
        repo: repo.id(),
        path: slash_path(text),
    })
}

/// Formats `path` alone for a one-repo project, else `name:path`.
#[must_use]
pub fn format_repo_path(project: &Project, path: &RepoPath) -> String {
    if project.repos().len() <= 1 {
        return path.path.clone();
    }
    let Some(repo) = project.repos().iter().find(|repo| repo.id() == path.repo) else {
        return path.path.clone();
    };
    format!("{}:{}", repo.name().as_str(), path.path)
}

fn slash_path(text: &str) -> String {
    text.replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::abs_path;
    use crate::{ProjectId, ProjectName, Repo, RepoName};
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn repo(project: ProjectId, id: u128, name: &str, folder: &str) -> Repo {
        Repo::new(
            RepoId::from_uuid(Uuid::from_u128(id)),
            project,
            RepoName::new(name).unwrap(),
            abs_path(folder),
            "main".into(),
            None,
            Vec::new(),
        )
        .unwrap()
    }

    fn project_with(repos: Vec<Repo>) -> Project {
        let id = ProjectId::from_uuid(Uuid::from_u128(10));
        let mut project = Project::new(
            id,
            ProjectName::new("Demo").unwrap(),
            OffsetDateTime::UNIX_EPOCH,
        );
        project.set_root(abs_path("demo")).unwrap();
        project.set_repos(repos).unwrap();
        project
    }

    fn two_repos() -> Project {
        let id = ProjectId::from_uuid(Uuid::from_u128(10));
        project_with(vec![
            repo(id, 1, "backend", "back"),
            repo(id, 2, "frontend", "front"),
        ])
    }

    #[test]
    fn parse_and_format_one_repo_vs_two() {
        let id = ProjectId::from_uuid(Uuid::from_u128(10));
        let one = project_with(vec![repo(id, 1, "main", "one")]);
        let parsed = parse_repo_path(&one, "src/lib.rs").unwrap();
        assert_eq!(parsed.path, "src/lib.rs");
        assert_eq!(format_repo_path(&one, &parsed), "src/lib.rs");

        let two = two_repos();
        let named = parse_repo_path(&two, "frontend:src/app.ts").unwrap();
        assert_eq!(named.repo, RepoId::from_uuid(Uuid::from_u128(2)));
        assert_eq!(named.path, "src/app.ts");
        assert_eq!(format_repo_path(&two, &named), "frontend:src/app.ts");
        let plain = parse_repo_path(&two, "src/lib.rs").unwrap();
        assert_eq!(plain.repo, two.primary_repo().unwrap().id());
        assert_eq!(format_repo_path(&two, &plain), "backend:src/lib.rs");
    }

    #[test]
    fn unknown_prefix_root_and_windows_drive() {
        let two = two_repos();
        let unknown = parse_repo_path(&two, "other:src/lib.rs").unwrap();
        assert_eq!(unknown.repo, two.primary_repo().unwrap().id());
        assert_eq!(unknown.path, "other:src/lib.rs");

        let root = parse_repo_path(&two, "frontend:").unwrap();
        assert_eq!(root.repo, RepoId::from_uuid(Uuid::from_u128(2)));
        assert_eq!(root.path, "");
        assert_eq!(format_repo_path(&two, &root), "frontend:");

        let drive = parse_repo_path(&two, "C:x").unwrap();
        assert_eq!(drive.repo, two.primary_repo().unwrap().id());
        assert_eq!(drive.path, "C:x");
    }

    #[test]
    fn repo_prefix_selects_named_repo_only() {
        let two = two_repos();
        assert_eq!(
            repo_prefix(&two, "frontend:src/app.ts"),
            Some((RepoId::from_uuid(Uuid::from_u128(2)), "src/app.ts"))
        );
        assert_eq!(repo_prefix(&two, "other:src/lib.rs"), None);
        assert_eq!(repo_prefix(&two, "src/lib.rs"), None);
    }
}
